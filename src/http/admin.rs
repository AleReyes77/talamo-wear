//! El panel del equipo: pedidos, citas, existencias, precios, galería y clientes.

use std::collections::HashMap;

use askama::Template;
use axum::{
    Form,
    extract::{Multipart, Path, Query, State},
    response::{Html, Redirect},
};
use jiff::{ToSpan, civil::Date};
use serde::Deserialize;

use super::{
    AppState,
    error::{AppError, PageError},
    session::Admin,
    uploads,
    view::filters,
};
use crate::{
    domain::{Rejection, calendar, tidy},
    store::{
        Appointment, Customer, Low, Media, Order, OrderItem, Payment, Sales,
        resources::{self, Field, Kind, RESOURCES, Resource, Values},
    },
};

type Page = Result<Html<String>, PageError>;
type Done = Result<Redirect, PageError>;

/// Lo que necesita `admin/base.html`.
struct Frame {
    css: String,
    js: String,
    /// Dónde está la persona, para marcarlo en el menú.
    place: String,
    tables: &'static [Resource],
}

impl Frame {
    fn new(state: &AppState, place: &str) -> Self {
        Self {
            css: state.assets.url("app.css"),
            js: state.assets.url("app.js"),
            place: place.to_owned(),
            tables: RESOURCES,
        }
    }
}

/// Un pedido con sus prendas.
struct Row {
    order: Order,
    items: Vec<OrderItem>,
}

async fn with_items(state: &AppState, orders: Vec<Order>) -> Result<Vec<Row>, AppError> {
    let mut rows = Vec::with_capacity(orders.len());
    for order in orders {
        let items = state.shop.store.items(order.id).await?;
        rows.push(Row { order, items });
    }
    Ok(rows)
}

#[derive(Template)]
#[template(path = "admin/today.html")]
struct Today {
    frame: Frame,
    date: Date,
    day: Sales,
    month: Sales,
    rows: Vec<Row>,
    visits: Vec<Appointment>,
    low: Vec<Low>,
}

pub async fn today(State(state): State<AppState>, _: Admin) -> Page {
    let now = calendar::now();
    let since = |days: i64| {
        let start = now.date().saturating_sub(days.days()).to_zoned(now.time_zone().clone());
        start.map_or(0, |moment| moment.timestamp().as_second())
    };
    let store = &state.shop.store;
    let (day, month, orders, visits, low) = tokio::try_join!(
        store.sales_since(since(0)),
        store.sales_since(since(30)),
        store.orders_in("abiertos"),
        store.appointments_from(now.date()),
        store.running_low()
    )?;
    let page = Today {
        frame: Frame::new(&state, "hoy"),
        date: now.date(),
        day,
        month,
        rows: with_items(&state, orders).await?,
        visits,
        low,
    };
    Ok(Html(page.render()?))
}

/// Los estados por los que se puede filtrar la lista de pedidos.
const STATES: [(&str, &str); 7] = [
    ("abiertos", "Por atender"),
    ("pendiente", "Sin pagar"),
    ("confirmado", "Confirmados"),
    ("preparando", "En el taller"),
    ("enviado", "En camino"),
    ("entregado", "Entregados"),
    ("cancelado", "Cancelados"),
];

#[derive(Template)]
#[template(path = "admin/orders.html")]
struct Orders {
    frame: Frame,
    states: [(&'static str, &'static str); 7],
    chosen: &'static str,
    rows: Vec<Row>,
}

impl Orders {
    fn is_chosen(&self, key: &str) -> bool {
        self.chosen == key
    }
}

#[derive(Deserialize, Default)]
pub struct InState {
    #[serde(default)]
    estado: String,
}

pub async fn orders(State(state): State<AppState>, _: Admin, Query(asked): Query<InState>) -> Page {
    let chosen = STATES.iter().find(|(key, _)| *key == asked.estado).map_or("abiertos", |(key, _)| key);
    let orders = state.shop.store.orders_in(chosen).await?;
    let rows = with_items(&state, orders).await?;
    Ok(Html(Orders { frame: Frame::new(&state, "pedidos"), states: STATES, chosen, rows }.render()?))
}

#[derive(Template)]
#[template(path = "admin/order.html")]
struct OrderPage {
    frame: Frame,
    order: Order,
    items: Vec<OrderItem>,
    payments: Vec<Payment>,
    /// Lo que todavía se puede devolver con la pasarela.
    refundable: i64,
}

pub async fn order(State(state): State<AppState>, _: Admin, Path(code): Path<String>) -> Page {
    let store = &state.shop.store;
    let order = store.order(&code).await?;
    let (items, payments) = tokio::try_join!(store.items(order.id), store.payments(order.id))?;
    let charged = payments.iter().filter(|payment| payment.status == "cobrado");
    let refundable = charged.map(|payment| payment.amount_cents - payment.refunded_cents).sum();
    let page = OrderPage { frame: Frame::new(&state, "pedidos"), order, items, payments, refundable };
    Ok(Html(page.render()?))
}

#[derive(Template)]
#[template(path = "admin/search.html")]
struct Search {
    frame: Frame,
    text: String,
    rows: Vec<Row>,
    customers: Vec<Customer>,
    erased: Option<u64>,
}

#[derive(Deserialize, Default)]
pub struct Asked {
    #[serde(default)]
    q: String,
    borradas: Option<u64>,
}

pub async fn search(State(state): State<AppState>, _: Admin, Query(asked): Query<Asked>) -> Page {
    let text = tidy(&asked.q);
    let store = &state.shop.store;
    let orders = if text.is_empty() { Vec::new() } else { store.search_orders(&text).await? };
    let page = Search {
        frame: Frame::new(&state, "clientes"),
        customers: store.customers(&text).await?,
        rows: with_items(&state, orders).await?,
        erased: asked.borradas,
        text,
    };
    Ok(Html(page.render()?))
}

#[derive(Deserialize)]
pub struct Person {
    email: String,
}

pub async fn erase_customer(State(state): State<AppState>, _: Admin, Form(person): Form<Person>) -> Done {
    let erased = state.shop.store.erase_customer(person.email.trim()).await?;
    Ok(Redirect::to(&format!("/admin/buscar?borradas={erased}")))
}

#[derive(Deserialize)]
pub struct NewStatus {
    status: String,
}

pub async fn move_order(
    State(state): State<AppState>,
    _: Admin,
    Path(code): Path<String>,
    Form(new): Form<NewStatus>,
) -> Done {
    let shop = &state.shop;
    match new.status.as_str() {
        "cancelado" => drop(shop.cancel(&code, true).await?),
        "transferencia" => drop(shop.confirm_transfer(&code).await?),
        "devuelto" => shop.store.mark_returned(&code).await?,
        status => drop(shop.advance(&code, status).await?),
    }
    Ok(Redirect::to(&format!("/admin/pedidos/{code}")))
}

#[derive(Deserialize)]
pub struct Amount {
    amount: String,
}

pub async fn refund(
    State(state): State<AppState>,
    _: Admin,
    Path(code): Path<String>,
    Form(Amount { amount }): Form<Amount>,
) -> Done {
    let cents = resources::parse_money(&amount)
        .filter(|cents| *cents > 0)
        .ok_or_else(|| AppError::Invalid("Escribe cuánto devolver, como 25 o 25.50.".into()))?;
    state.shop.refund(&code, cents).await?;
    Ok(Redirect::to(&format!("/admin/pedidos/{code}")))
}

pub async fn move_visit(
    State(state): State<AppState>,
    _: Admin,
    Path(code): Path<String>,
    Form(new): Form<NewStatus>,
) -> Done {
    state.shop.move_visit(&code, &new.status).await?;
    Ok(Redirect::to("/admin"))
}

fn find(table: &str) -> Result<&'static Resource, AppError> {
    resources::find(table).ok_or(AppError::NotFound)
}

#[derive(Template)]
#[template(path = "admin/table.html")]
struct List {
    frame: Frame,
    resource: &'static Resource,
    products: Vec<(i64, String)>,
    rows: Vec<(i64, Values)>,
    saved: bool,
}

impl List {
    fn product(&self, id: &str) -> String {
        let found = self.products.iter().find(|(known, _)| known.to_string() == id);
        found.map(|(_, name)| name.clone()).unwrap_or_default()
    }

    /// Una celda, escrita para leer y no para editar.
    fn cell(&self, row: &Values, name: &str) -> String {
        let value = row.get(name).map_or("", String::as_str);
        match self.resource.kind(name) {
            Kind::Flag => if value == "1" { "Sí" } else { "No" }.into(),
            Kind::Money => format!("${value}"),
            Kind::Product => self.product(value),
            Kind::Weekdays => filters::dias(value, &()).unwrap_or_default(),
            _ if name == "percent" => format!("{value} %"),
            _ if value.chars().count() > 90 => value.chars().take(88).chain("…".chars()).collect(),
            _ => value.to_owned(),
        }
    }
}

#[derive(Deserialize, Default)]
pub struct Saved {
    #[serde(default)]
    guardado: String,
}

pub async fn table(
    State(state): State<AppState>,
    _: Admin,
    Path(table): Path<String>,
    Query(saved): Query<Saved>,
) -> Page {
    let resource = find(&table)?;
    let rows = state.shop.store.rows(resource).await?;
    let page = List {
        frame: Frame::new(&state, resource.table),
        products: state.shop.store.product_names().await?,
        resource,
        rows,
        saved: !saved.guardado.is_empty(),
    };
    Ok(Html(page.render()?))
}

#[derive(Template)]
#[template(path = "admin/row.html")]
struct Edit {
    frame: Frame,
    resource: &'static Resource,
    products: Vec<(i64, String)>,
    /// `None` mientras se crea.
    id: Option<i64>,
    values: Values,
    errors: HashMap<&'static str, String>,
}

impl Edit {
    fn value(&self, field: &Field) -> &str {
        self.values.get(field.name).map_or("", String::as_str)
    }

    fn error(&self, field: &Field) -> &str {
        self.errors.get(field.name).map_or("", String::as_str)
    }

    /// Qué control de formulario corresponde a cada dato.
    fn input(field: &Field) -> &'static str {
        match field.kind {
            Kind::Whole => "number",
            Kind::Date => "date",
            _ => "text",
        }
    }
}

/// `nueva` para crear; un número para corregir.
fn parse_id(id: &str) -> Result<Option<i64>, AppError> {
    if id == "nueva" { Ok(None) } else { id.parse().map(Some).map_err(|_| AppError::NotFound) }
}

pub async fn row(State(state): State<AppState>, _: Admin, Path((table, id)): Path<(String, String)>) -> Page {
    let resource = find(&table)?;
    let id = parse_id(&id)?;
    let values = match id {
        Some(id) => state.shop.store.row(resource, id).await?,
        None if resource.can_add => {
            Values::from([("visible".into(), "1".into()), ("weekdays".into(), "123456".into())])
        }
        None => return Err(AppError::NotFound.into()),
    };
    let products = state.shop.store.product_names().await?;
    let page =
        Edit { frame: Frame::new(&state, resource.table), resource, products, id, values, errors: HashMap::new() };
    Ok(Html(page.render()?))
}

pub async fn save(
    State(state): State<AppState>,
    _: Admin,
    Path((table, id)): Path<(String, String)>,
    Form(values): Form<Values>,
) -> Result<Result<Redirect, Html<String>>, PageError> {
    let resource = find(&table)?;
    let id = parse_id(&id)?;
    if id.is_none() && !resource.can_add {
        return Err(AppError::NotFound.into());
    }
    match state.shop.store.save_row(resource, id, &values).await? {
        Ok(()) => {
            state.shop.everything_changed().await;
            Ok(Ok(Redirect::to(&format!("/admin/tablas/{table}?guardado=1"))))
        }
        Err(Rejection(problems)) => {
            let errors = problems.into_iter().map(|problem| (problem.field, problem.message)).collect();
            let products = state.shop.store.product_names().await?;
            let page = Edit { frame: Frame::new(&state, resource.table), resource, products, id, values, errors };
            Ok(Err(Html(page.render()?)))
        }
    }
}

pub async fn delete(State(state): State<AppState>, _: Admin, Path((table, id)): Path<(String, i64)>) -> Done {
    state.shop.store.delete_row(find(&table)?, id).await?;
    state.shop.everything_changed().await;
    Ok(Redirect::to(&format!("/admin/tablas/{table}?guardado=1")))
}

#[derive(Template)]
#[template(path = "admin/gallery.html")]
struct Gallery {
    frame: Frame,
    media: Vec<Media>,
}

pub async fn gallery(State(state): State<AppState>, _: Admin) -> Page {
    let page = Gallery { frame: Frame::new(&state, "galeria"), media: state.shop.store.gallery(true).await? };
    Ok(Html(page.render()?))
}

#[derive(Default)]
struct Upload {
    file: Option<(&'static str, String)>,
    alt: String,
    width: i64,
    height: i64,
}

pub async fn upload(State(state): State<AppState>, _: Admin, form: Multipart) -> Done {
    let folder = &state.shop.config.uploads;
    let mut upload = Upload::default();
    let result = receive(form, &state, &mut upload).await;
    match (result, upload.file) {
        (Ok(()), Some((kind, name))) if !upload.alt.is_empty() => {
            state.shop.store.add_media(kind, &name, &upload.alt, (upload.width, upload.height)).await?;
            Ok(Redirect::to("/admin/galeria"))
        }
        (result, file) => {
            // Un archivo sin su ficha no se vería nunca: no se deja en el disco.
            if let Some((_, name)) = file {
                uploads::discard(folder, &name).await;
            }
            result?;
            Err(AppError::Invalid("Elige un archivo y describe lo que se ve en él.".into()).into())
        }
    }
}

async fn receive(mut form: Multipart, state: &AppState, upload: &mut Upload) -> Result<(), AppError> {
    let broken = |_| AppError::Invalid("El formulario no llegó completo.".into());
    while let Some(field) = form.next_field().await.map_err(broken)? {
        match field.name().unwrap_or_default() {
            "file" if upload.file.is_none() => {
                upload.file = Some(uploads::save(field, &state.shop.config.uploads).await?);
            }
            "alt" => upload.alt = tidy(&field.text().await.map_err(broken)?).chars().take(160).collect(),
            name @ ("width" | "height") => {
                let side = if name == "width" { &mut upload.width } else { &mut upload.height };
                // Solo sirve para reservar el espacio: si no llega, se supone 4:3.
                let fallback = if name == "width" { 4 } else { 3 };
                *side = field
                    .text()
                    .await
                    .map_err(broken)?
                    .parse()
                    .ok()
                    .filter(|side| (1..=20_000).contains(side))
                    .unwrap_or(fallback);
            }
            _ => {}
        }
    }
    if upload.width == 0 || upload.height == 0 {
        (upload.width, upload.height) = (4, 3);
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Shown {
    visible: bool,
}

pub async fn show_media(
    State(state): State<AppState>,
    _: Admin,
    Path(id): Path<i64>,
    Form(shown): Form<Shown>,
) -> Done {
    state.shop.store.show_media(id, shown.visible).await?;
    Ok(Redirect::to("/admin/galeria"))
}

pub async fn delete_media(State(state): State<AppState>, _: Admin, Path(id): Path<i64>) -> Done {
    if let Some(file) = state.shop.store.remove_media(id).await? {
        uploads::discard(&state.shop.config.uploads, &file).await;
    }
    Ok(Redirect::to("/admin/galeria"))
}

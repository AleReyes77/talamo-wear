-- Fechas en ISO (AAAA-MM-DD), horas en minutos desde medianoche y dinero en centavos de dólar.

CREATE TABLE users (
    id INTEGER PRIMARY KEY,
    email TEXT NOT NULL UNIQUE COLLATE NOCASE,
    name TEXT NOT NULL,
    phone TEXT NOT NULL DEFAULT '',
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'cliente' CHECK (role IN ('cliente', 'admin')),
    created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE sessions (
    token_hash TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
) STRICT;

CREATE TABLE outbox (
    id INTEGER PRIMARY KEY,
    recipient TEXT NOT NULL,
    subject TEXT NOT NULL,
    body TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    next_at INTEGER NOT NULL,
    sent_at INTEGER
) STRICT;

CREATE TABLE products (
    id INTEGER PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('camisas', 'abrigos', 'punto', 'pantalones', 'calzado', 'accesorios')),
    kind TEXT NOT NULL,
    tagline TEXT NOT NULL,
    description TEXT NOT NULL,
    -- Qué tela de `static/telas` cubre la página al abrir la prenda.
    fabric TEXT NOT NULL CHECK (fabric IN ('lino', 'mezclilla', 'espiga', 'saten', 'ante', 'terciopelo', 'punto')),
    composition TEXT NOT NULL,
    care TEXT NOT NULL,
    price_cents INTEGER NOT NULL CHECK (price_cents > 0),
    image TEXT NOT NULL,
    shape TEXT NOT NULL DEFAULT 'alto' CHECK (shape IN ('alto', 'ancho')),
    alt TEXT NOT NULL,
    embroidery INTEGER NOT NULL DEFAULT 1 CHECK (embroidery IN (0, 1)),
    position INTEGER NOT NULL DEFAULT 0,
    visible INTEGER NOT NULL DEFAULT 1 CHECK (visible IN (0, 1))
) STRICT;

-- Una fila por color y talla. `stock` es lo que queda por vender: baja al hacer
-- el pedido y vuelve si el pedido se cancela o nadie lo paga.
CREATE TABLE variants (
    id INTEGER PRIMARY KEY,
    product_id INTEGER NOT NULL REFERENCES products (id) ON DELETE CASCADE,
    color TEXT NOT NULL,
    size TEXT NOT NULL,
    stock INTEGER NOT NULL DEFAULT 0 CHECK (stock >= 0),
    position INTEGER NOT NULL DEFAULT 0,
    visible INTEGER NOT NULL DEFAULT 1 CHECK (visible IN (0, 1)),
    UNIQUE (product_id, color, size)
) STRICT;

CREATE TABLE seasons (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    percent INTEGER NOT NULL CHECK (percent BETWEEN -90 AND 100),
    category TEXT NOT NULL DEFAULT 'todo',
    starts_on TEXT NOT NULL,
    ends_on TEXT NOT NULL,
    visible INTEGER NOT NULL DEFAULT 1 CHECK (visible IN (0, 1)),
    CHECK (ends_on >= starts_on)
) STRICT;

CREATE TABLE coupons (
    id INTEGER PRIMARY KEY,
    code TEXT NOT NULL UNIQUE COLLATE NOCASE,
    description TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('porcentaje', 'monto')),
    value INTEGER NOT NULL CHECK (value > 0),
    min_total_cents INTEGER NOT NULL DEFAULT 0 CHECK (min_total_cents >= 0),
    starts_on TEXT NOT NULL,
    ends_on TEXT NOT NULL,
    max_uses INTEGER NOT NULL DEFAULT 0 CHECK (max_uses >= 0),
    public INTEGER NOT NULL DEFAULT 0 CHECK (public IN (0, 1)),
    visible INTEGER NOT NULL DEFAULT 1 CHECK (visible IN (0, 1)),
    CHECK (ends_on >= starts_on),
    CHECK (kind = 'monto' OR value <= 100)
) STRICT;

CREATE TABLE deliveries (
    id INTEGER PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    price_cents INTEGER NOT NULL CHECK (price_cents >= 0),
    -- A partir de este total el envío es gratis. 0: nunca.
    free_from_cents INTEGER NOT NULL DEFAULT 0 CHECK (free_from_cents >= 0),
    needs_address INTEGER NOT NULL DEFAULT 1 CHECK (needs_address IN (0, 1)),
    pay_on_arrival INTEGER NOT NULL DEFAULT 1 CHECK (pay_on_arrival IN (0, 1)),
    position INTEGER NOT NULL DEFAULT 0,
    visible INTEGER NOT NULL DEFAULT 1 CHECK (visible IN (0, 1))
) STRICT;

CREATE TABLE orders (
    id INTEGER PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    user_id INTEGER REFERENCES users (id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    email TEXT NOT NULL,
    phone TEXT NOT NULL,
    delivery_id INTEGER NOT NULL REFERENCES deliveries (id),
    address TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    subtotal_cents INTEGER NOT NULL CHECK (subtotal_cents >= 0),
    discount_cents INTEGER NOT NULL CHECK (discount_cents >= 0),
    shipping_cents INTEGER NOT NULL CHECK (shipping_cents >= 0),
    total_cents INTEGER NOT NULL CHECK (total_cents >= 0),
    coupon_id INTEGER REFERENCES coupons (id),
    status TEXT NOT NULL CHECK (status IN ('pendiente', 'confirmado', 'preparando', 'enviado', 'entregado', 'cancelado')),
    method TEXT NOT NULL CHECK (method IN ('tarjeta', 'paypal', 'prueba', 'transferencia', 'entrega')),
    payment TEXT NOT NULL CHECK (payment IN ('pendiente', 'por_verificar', 'al_recibir', 'pagado', 'por_devolver', 'devuelto_parte', 'devuelto')),
    -- Hasta cuándo se guardan las prendas mientras se paga. 0: sin límite.
    hold_until INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX orders_by_status ON orders (status, hold_until);
CREATE INDEX orders_by_user ON orders (user_id);

CREATE TABLE order_items (
    id INTEGER PRIMARY KEY,
    order_id INTEGER NOT NULL REFERENCES orders (id) ON DELETE CASCADE,
    variant_id INTEGER NOT NULL REFERENCES variants (id),
    name TEXT NOT NULL,
    color TEXT NOT NULL,
    size TEXT NOT NULL,
    image TEXT NOT NULL,
    initials TEXT NOT NULL DEFAULT '',
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    unit_cents INTEGER NOT NULL CHECK (unit_cents >= 0)
) STRICT;
CREATE INDEX items_by_order ON order_items (order_id);

-- Cada intento de cobro con una pasarela.
CREATE TABLE payments (
    id INTEGER PRIMARY KEY,
    order_id INTEGER NOT NULL REFERENCES orders (id) ON DELETE CASCADE,
    provider TEXT NOT NULL,
    -- Cómo lo llama la pasarela: `pi_…` en Stripe o el número de orden en PayPal.
    reference TEXT NOT NULL,
    -- Lo que se devuelve: en PayPal es la captura, que se conoce al cobrar.
    charge TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL CHECK (status IN ('abierto', 'cobrado', 'rechazado', 'anulado')),
    amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
    refunded_cents INTEGER NOT NULL DEFAULT 0 CHECK (refunded_cents BETWEEN 0 AND amount_cents),
    created_at INTEGER NOT NULL,
    UNIQUE (provider, reference)
) STRICT;
CREATE INDEX payments_by_order ON payments (order_id);

-- Avisos ya atendidos: una pasarela puede mandar el mismo varias veces.
CREATE TABLE payment_events (
    id TEXT PRIMARY KEY,
    received_at INTEGER NOT NULL
) STRICT;

CREATE TABLE services (
    id INTEGER PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    summary TEXT NOT NULL,
    description TEXT NOT NULL,
    minutes INTEGER NOT NULL CHECK (minutes BETWEEN 15 AND 240),
    price_cents INTEGER NOT NULL DEFAULT 0 CHECK (price_cents >= 0),
    weekdays TEXT NOT NULL,
    image TEXT NOT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    visible INTEGER NOT NULL DEFAULT 1 CHECK (visible IN (0, 1))
) STRICT;

CREATE TABLE appointments (
    id INTEGER PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    user_id INTEGER REFERENCES users (id) ON DELETE SET NULL,
    service_id INTEGER NOT NULL REFERENCES services (id),
    date TEXT NOT NULL,
    start_min INTEGER NOT NULL,
    end_min INTEGER NOT NULL,
    name TEXT NOT NULL,
    email TEXT NOT NULL,
    phone TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'confirmada' CHECK (status IN ('confirmada', 'atendida', 'no_vino', 'cancelada')),
    created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX appointments_by_date ON appointments (date);

CREATE TABLE closures (
    id INTEGER PRIMARY KEY,
    date TEXT NOT NULL UNIQUE,
    reason TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE TABLE reviews (
    id INTEGER PRIMARY KEY,
    order_id INTEGER UNIQUE REFERENCES orders (id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    piece TEXT NOT NULL DEFAULT '',
    rating INTEGER NOT NULL CHECK (rating BETWEEN 1 AND 5),
    body TEXT NOT NULL,
    -- Texto de ejemplo mientras no hay opiniones reales. El sitio lo dice.
    sample INTEGER NOT NULL DEFAULT 0 CHECK (sample IN (0, 1)),
    visible INTEGER NOT NULL DEFAULT 0 CHECK (visible IN (0, 1)),
    created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE media (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('foto', 'video')),
    file TEXT NOT NULL,
    alt TEXT NOT NULL,
    width INTEGER NOT NULL CHECK (width > 0),
    height INTEGER NOT NULL CHECK (height > 0),
    uploaded INTEGER NOT NULL DEFAULT 0 CHECK (uploaded IN (0, 1)),
    position INTEGER NOT NULL DEFAULT 0,
    visible INTEGER NOT NULL DEFAULT 1 CHECK (visible IN (0, 1))
) STRICT;

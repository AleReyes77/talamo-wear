# Cobros

## Cómo funciona

1. La página manda qué prendas van en la bolsa. **El precio lo calcula siempre el servidor**, con la temporada, el cupón y la entrega.
2. Al confirmar, el servidor aparta las tallas y crea el pedido en la misma transacción. Si dos personas quieren la última, una la aparta y la otra ve que ya no queda.
3. Se abre el cobro. El número de la tarjeta se escribe en un marco de Stripe o en la página de PayPal: **nunca pasa por este servidor ni se guarda**.
4. El pedido queda pagado cuando lo confirma el proveedor, no cuando lo dice el navegador. Llega por dos caminos: la consulta directa al volver y un aviso firmado. Da igual cuál llegue primero o si el aviso se repite: se cuenta una sola vez.
5. Si nadie paga a tiempo, las tallas vuelven solas a la tienda.

| Forma | Aparece cuando |
| --- | --- |
| Tarjeta, Apple Pay y Google Pay | Están las tres claves de Stripe |
| PayPal | Están los tres datos de PayPal |
| Transferencia | `BANK_DETAILS` tiene los datos de la cuenta |
| Al recibir | La forma de entrega lo permite (se marca en el panel) |
| Tarjetas de prueba | Solo en desarrollo |

## Stripe

Antes de empezar, revisa en [stripe.com/global](https://stripe.com/global) si puedes abrir cuenta desde tu país.

1. En el panel de Stripe, en modo de prueba, copia la clave secreta y la publicable.
2. Crea un aviso (*webhook*) hacia `https://tu-dominio/api/pagos/stripe` con estos eventos: `payment_intent.succeeded`, `payment_intent.payment_failed`, `payment_intent.canceled` y `charge.refunded`. Copia su secreto de firma.
3. Pon los tres datos en `.env`: `STRIPE_SECRET_KEY`, `STRIPE_PUBLISHABLE_KEY` y `STRIPE_WEBHOOK_SECRET`.
4. Compra con la tarjeta de prueba `4242 4242 4242 4242`. Si todo va bien, cambia las tres claves por las de verdad.

Apple Pay y Google Pay salen solos en los teléfonos que los tienen. Apple Pay pide además registrar el dominio en el panel de Stripe.

## PayPal

1. En [developer.paypal.com](https://developer.paypal.com) crea una aplicación y copia su identificador y su secreto.
2. Agrégale un aviso hacia `https://tu-dominio/api/pagos/paypal` con `CHECKOUT.ORDER.APPROVED` y `PAYMENT.CAPTURE.COMPLETED`. Copia el identificador del aviso.
3. Pon en `.env`: `PAYPAL_CLIENT_ID`, `PAYPAL_SECRET`, `PAYPAL_WEBHOOK_ID` y `PAYPAL_ENV=sandbox`. Para cobrar de verdad, repite con los datos reales y `PAYPAL_ENV=live`.

## Transferencia

`BANK_DETAILS=Banco|Cuenta en dólares 000 000 0000|A nombre de …`. Cada barra es una línea. El cliente ve los datos con el código de su pedido como referencia, y el equipo lo marca como pagado en el panel cuando llega el dinero.

## Devoluciones

Se hacen desde el pedido, en el panel. Con Stripe y PayPal el dinero regresa a la misma tarjeta o cuenta; con transferencia y pago al recibir se anota y se devuelve en persona.

## Lo que está probado y lo que falta

Las pruebas de `tests/api.rs` recorren los cobros contra un banco de mentira: pagos que pasan, que fallan, avisos repetidos, avisos con firma falsa y devoluciones. Falta lo que solo se puede hacer con cuentas propias: una compra en el modo de prueba de Stripe y otra en el de PayPal.

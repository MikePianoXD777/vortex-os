//! Lo que habla con Cloudflare: la base D1 `DB`, el limitador `LIMITE` y el secreto `ADMIN_TOKEN`.

use serde_json::json;
use worker::wasm_bindgen::JsValue;
use worker::{Context, Date, Env, Method, Request, Response, Result, event};

use crate::logica::{self, Fila};

#[event(fetch)]
async fn principal(mut req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let respuesta = match (req.method(), req.path().as_str()) {
        (Method::Get, "/") => Response::from_json(&json!({
            "servicio": "Conteo anónimo de Vortexine's",
            "guarda": "solo cuántas PCs avisaron cada semana, por versión y edición",
            "codigo": "https://github.com/MikePianoXD777/vortex-os/tree/main/servidor/conteo",
        })),
        (Method::Post, "/contar") => contar(&mut req, &env).await,
        (Method::Get, "/resumen") => resumen(&req, &env).await,
        _ => Response::error("no existe", 404),
    };
    // Un error interno no le enseña nada al cliente.
    respuesta.or_else(|e| {
        worker::console_error!("{e}");
        Response::error("error del servidor", 500)
    })
}

async fn contar(req: &mut Request, env: &Env) -> Result<Response> {
    // La IP solo sirve para el limitador, en memoria de Cloudflare; no se guarda.
    let ip = req.headers().get("cf-connecting-ip")?.unwrap_or_default();
    if !env.rate_limiter("LIMITE")?.limit(ip).await?.success {
        return Response::empty().map(|r| r.with_status(429));
    }
    let cuerpo = req.text().await.unwrap_or_default();
    let hoy = i64::try_from(Date::now().as_millis() / 86_400_000).unwrap_or(0);
    let Some(a) = logica::validar(&cuerpo, hoy) else {
        return Response::error("aviso mal formado", 400);
    };
    env.d1("DB")?
        .prepare(
            "INSERT INTO conteo (semana, version, edicion, n) VALUES (?1, ?2, ?3, 1) \
             ON CONFLICT (semana, version, edicion) DO UPDATE SET n = n + 1",
        )
        .bind(&[
            JsValue::from_str(&a.semana),
            JsValue::from_str(&a.version),
            JsValue::from_str(&a.edicion),
        ])?
        .run()
        .await?;
    Response::empty().map(|r| r.with_status(204))
}

async fn resumen(req: &Request, env: &Env) -> Result<Response> {
    let esperado = env
        .secret("ADMIN_TOKEN")
        .map(|s| s.to_string())
        .unwrap_or_default();
    let cabecera = req.headers().get("authorization")?;
    if !logica::es_admin(cabecera.as_deref(), &esperado) {
        return Response::error("no autorizado", 401);
    }
    let filas: Vec<Fila> = env
        .d1("DB")?
        .prepare("SELECT semana, version, edicion, n FROM conteo ORDER BY semana DESC LIMIT 1000")
        .all()
        .await?
        .results()?;
    Response::from_json(&json!({ "filas": filas }))
}

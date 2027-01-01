use std::cell::RefCell;

use wasm_bindgen::prelude::*;

use super::wasm::in_library;

thread_local! {
    static DB: RefCell<Option<web_sys::IdbDatabase>> = const { RefCell::new(None) };
}

async fn database() -> Result<web_sys::IdbDatabase, String> {
    if let Some(db) = DB.with(|slot| slot.borrow().clone()) {
        return Ok(db);
    }
    let db = open_database().await?;
    DB.with(|slot| *slot.borrow_mut() = Some(db.clone()));
    Ok(db)
}

async fn open_database() -> Result<web_sys::IdbDatabase, String> {
    let window = web_sys::window().ok_or_else(|| "Could not open the library".to_string())?;
    let factory = window
        .indexed_db()
        .map_err(js_message)?
        .ok_or_else(|| "Could not open the library".to_string())?;
    let request = factory
        .open_with_u32("pudduscroll", 1)
        .map_err(js_message)?;
    let upgrade = request.clone();
    let on_upgrade = Closure::once(move |_event: web_sys::IdbVersionChangeEvent| {
        let Ok(value) = upgrade.result() else {
            return;
        };
        let Ok(db) = value.dyn_into::<web_sys::IdbDatabase>() else {
            return;
        };
        if !db.object_store_names().contains("files") {
            let _ = db.create_object_store("files");
        }
    });
    request.set_onupgradeneeded(Some(on_upgrade.as_ref().unchecked_ref()));
    on_upgrade.forget();
    let value = await_request(request.into()).await?;
    value
        .dyn_into::<web_sys::IdbDatabase>()
        .map_err(|_| "Could not open the library".to_string())
}

pub(super) async fn load_library() -> Result<Vec<(String, Vec<u8>)>, String> {
    let db = database().await?;
    let transaction = db
        .transaction_with_str_and_mode("files", web_sys::IdbTransactionMode::Readonly)
        .map_err(js_message)?;
    let store = transaction.object_store("files").map_err(js_message)?;
    let keys_request = store.get_all_keys().map_err(js_message)?;
    let values_request = store.get_all().map_err(js_message)?;
    let keys = js_sys::Array::from(&await_request(keys_request).await?);
    let values = js_sys::Array::from(&await_request(values_request).await?);
    let mut files = Vec::new();
    for (key, value) in keys.iter().zip(values.iter()) {
        let Some(key) = key.as_string() else {
            continue;
        };
        let Ok(bytes) = value.dyn_into::<js_sys::Uint8Array>() else {
            continue;
        };
        files.push((key, bytes.to_vec()));
    }
    Ok(files)
}

pub(super) async fn save_library(files: &[(String, Vec<u8>)]) -> Result<(), String> {
    let db = database().await?;
    let transaction = db
        .transaction_with_str_and_mode("files", web_sys::IdbTransactionMode::Readwrite)
        .map_err(js_message)?;
    let store = transaction.object_store("files").map_err(js_message)?;
    let clear = store.clear().map_err(js_message)?;
    let mut writes = Vec::new();
    for (key, bytes) in files {
        if !in_library(key) {
            continue;
        }
        let data = js_sys::Uint8Array::from(bytes.as_slice());
        writes.push(
            store
                .put_with_key(data.unchecked_ref(), &JsValue::from_str(key))
                .map_err(js_message)?,
        );
    }
    let saved = await_transaction(transaction).await;
    drop(clear);
    drop(writes);
    saved
}

async fn await_request(request: web_sys::IdbRequest) -> Result<JsValue, String> {
    let mut succeeded = Some(request.clone());
    let mut failed = Some(request.clone());
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let Some(succeeded) = succeeded.take() else {
            return;
        };
        let Some(failed) = failed.take() else {
            return;
        };
        let on_success = Closure::once(move || {
            let value = succeeded.result().unwrap_or(JsValue::NULL);
            let _ = resolve.call1(&JsValue::UNDEFINED, &value);
        });
        let on_error = Closure::once(move || {
            let message = match failed.error() {
                Ok(Some(error)) => error.message(),
                _ => "Could not store the library".to_string(),
            };
            let _ = reject.call1(&JsValue::UNDEFINED, &JsValue::from_str(&message));
        });
        request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
        request.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        on_success.forget();
        on_error.forget();
    });
    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(js_message)
}

async fn await_transaction(transaction: web_sys::IdbTransaction) -> Result<(), String> {
    let mut failed = Some(transaction.clone());
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let Some(failed) = failed.take() else {
            return;
        };
        let on_complete = Closure::once(move || {
            let _ = resolve.call0(&JsValue::UNDEFINED);
        });
        let on_error = Closure::once(move || {
            let message = failed
                .error()
                .map(|error| error.message())
                .unwrap_or_else(|| "Could not store the library".to_string());
            let _ = reject.call1(&JsValue::UNDEFINED, &JsValue::from_str(&message));
        });
        transaction.set_oncomplete(Some(on_complete.as_ref().unchecked_ref()));
        transaction.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        on_complete.forget();
        on_error.forget();
    });
    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map(|_| ())
        .map_err(js_message)
}

fn js_message(value: JsValue) -> String {
    value
        .as_string()
        .or_else(|| {
            value
                .dyn_ref::<web_sys::DomException>()
                .map(web_sys::DomException::message)
        })
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| "Could not store the library".to_string())
}

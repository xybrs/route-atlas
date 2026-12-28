//! Fetches a mountain: its text, two terrain pictures and two photos.

use crate::{
    dom, route,
    route::Id,
    stage::Photos,
    state::{Atlas, Load, Open},
};
use atlas::{Entry, Mountain, Square};
use futures_util::future::try_join5;
use ground::{Grid, Ground, read_png};
use js_sys::{Array, Reflect, Uint8Array};
use leptos::{prelude::*, task::spawn_local};
use std::{rc::Rc, sync::Arc};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, AbortSignal, ColorSpaceConversion, ImageBitmap, ImageBitmapOptions, ReadableStreamDefaultReader,
    RequestInit, Response, console,
};

/// What's being fetched, and the last few mountains, so that going back is instant.
#[derive(Default)]
pub struct Loader {
    job: Option<AbortController>,
    recent: Vec<(Id, Arc<Open>, Rc<Photos>)>,
}

/// A mountain takes 20 to 40 MB of memory.
const RECENT: usize = 2;

impl Loader {
    /// Stops what's being fetched.
    pub fn stop(&mut self) {
        if let Some(job) = self.job.take() {
            job.abort();
        }
    }
}

impl Atlas {
    /// Opens another mountain. `route` is the one to start with.
    pub fn go(self, id: &str, route: Option<Id>) {
        let (Some(entry), Ok(job)) = (self.entry(id), AbortController::new()) else { return };
        let signal = job.signal();
        self.loader.update_value(|loader| {
            loader.stop();
            loader.job = Some(job);
        });
        self.leave(id.into());
        spawn_local(async move {
            let found = self.find(&entry, &signal).await;
            if signal.aborted() {
                return;
            }
            match found {
                Ok((open, photos)) => {
                    self.on_stage(|stage| stage.show(open.clone(), photos));
                    self.arrive(open, route);
                }
                Err(error) => {
                    console::error_1(&error);
                    self.load.set(Load::Failed);
                }
            }
        });
    }

    async fn find(self, entry: &Entry, signal: &AbortSignal) -> Result<(Arc<Open>, Rc<Photos>), JsValue> {
        let id = Id::from(entry.id.as_str());
        let recent =
            self.loader.with_value(|l| l.recent.iter().find(|r| r.0 == id).map(|r| (r.1.clone(), r.2.clone())));
        let (open, photos) = match recent {
            Some(found) => found,
            None => self.fetch(entry, signal).await?,
        };
        if !signal.aborted() {
            self.loader.update_value(|loader| {
                loader.recent.retain(|r| r.0 != id);
                loader.recent.insert(0, (id, open.clone(), photos.clone()));
                loader.recent.truncate(RECENT);
            });
        }
        Ok((open, photos))
    }

    async fn fetch(self, entry: &Entry, signal: &AbortSignal) -> Result<(Arc<Open>, Rc<Photos>), JsValue> {
        let home = self.setup.with_value(|s| s.home.clone());
        let tell = move |bytes: f64| {
            self.load.update(|load| {
                if let Load::Waiting(got) = load {
                    *got += bytes;
                }
            });
        };
        let file = |name: &str| parts(format!("{home}mountains/{}/{name}?v={}", entry.id, entry.version), signal, tell);
        let (text, near, far, photo, photo_far) = try_join5(
            file("routes.json"),
            file("terrain.png"),
            file("terrain-far.png"),
            file("photo.jpg"),
            file("photo-far.jpg"),
        )
        .await?;
        let photos = Photos { near: picture(&photo).await?, far: picture(&photo_far).await? };

        dom::breathe().await;
        let mountain: Mountain = serde_json::from_slice(&bytes(&text)).map_err(|e| e.to_string())?;
        let grid = |square: Square, file: &Array| -> Result<Grid, JsValue> {
            Ok(square.grid(&read_png(&bytes(file)).map_err(|e| e.to_string())?))
        };
        let ground = Ground::new(grid(mountain.near, &near)?, grid(mountain.far, &far)?);
        let known = route::known(&mountain, &ground).into_iter().map(Arc::new).collect();
        Ok((Arc::new(Open { mountain, ground, known }), Rc::new(photos)))
    }
}

/// Fetches a file in pieces, and says how large each one is.
async fn parts(url: String, signal: &AbortSignal, tell: impl Fn(f64)) -> Result<Array, JsValue> {
    let options = RequestInit::new();
    options.set_signal(Some(signal));
    let response: Response = JsFuture::from(window().fetch_with_str_and_init(&url, &options)).await?.unchecked_into();
    if !response.ok() {
        return Err(format!("{url} answered {}", response.status()).into());
    }
    let parts = Array::new();
    let Some(body) = response.body() else { return Ok(parts) };
    let reader: ReadableStreamDefaultReader = body.get_reader().unchecked_into();
    loop {
        let part = JsFuture::from(reader.read()).await?;
        if Reflect::get(&part, &"done".into())?.is_truthy() {
            return Ok(parts);
        }
        let part: Uint8Array = Reflect::get(&part, &"value".into())?.unchecked_into();
        tell(part.length() as f64);
        parts.push(&part);
    }
}

fn bytes(parts: &Array) -> Vec<u8> {
    let mut bytes = Vec::new();
    for part in parts.iter() {
        bytes.extend(part.unchecked_into::<Uint8Array>().to_vec());
    }
    bytes
}

async fn picture(parts: &Array) -> Result<ImageBitmap, JsValue> {
    let blob = dom::blob(parts, "image/jpeg")?;
    let options = ImageBitmapOptions::new();
    options.set_color_space_conversion(ColorSpaceConversion::None);
    let made = match window().create_image_bitmap_with_blob_and_image_bitmap_options(&blob, &options) {
        Ok(promise) => JsFuture::from(promise).await,
        Err(error) => Err(error),
    };
    // Older browsers don't take options.
    let made = match made {
        Ok(picture) => picture,
        Err(_) => JsFuture::from(window().create_image_bitmap_with_blob(&blob)?).await?,
    };
    Ok(made.unchecked_into())
}

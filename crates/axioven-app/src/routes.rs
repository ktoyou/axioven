use super::{Reply, decode};
use axiovenc::{Data, Operation, Shape};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

/// Dependencies belong in the adapter's constructor. No global service lookup.
pub trait Handler: Send + Sync {
    fn operation(&self) -> &Operation;
    fn input(&self) -> Shape {
        self.operation().input().clone()
    }
    fn handle(&self, request: Data) -> Reply;
}

impl Handler for Operation {
    fn operation(&self) -> &Operation {
        self
    }
    fn handle(&self, request: Data) -> Reply {
        self.call(request).into()
    }
}

#[derive(Clone, Copy)]
pub struct RouteInfo<'a> {
    pub path: &'a str,
    pub operation: &'a str,
}

pub trait Middleware: Send + Sync {
    fn handle(&self, info: RouteInfo<'_>, next: Next<'_>) -> Reply;
}

pub struct Next<'a> {
    info: RouteInfo<'a>,
    layers: &'a [Box<dyn Middleware>],
    handler: &'a dyn Handler,
    request: Data,
}

impl Next<'_> {
    /// Consuming the continuation prevents double dispatch.
    ///
    /// ```compile_fail
    /// fn twice(next:axioven_app::Next<'_>){
    ///     next.run();
    ///     next.run();
    /// }
    /// ```
    pub fn run(self) -> Reply {
        if let Some((head, rest)) = self.layers.split_first() {
            head.handle(
                self.info,
                Next {
                    layers: rest,
                    ..self
                },
            )
        } else {
            self.handler.handle(self.request)
        }
    }
}

#[derive(Default, Clone)]
pub struct RequestCount(Arc<AtomicUsize>);
impl RequestCount {
    pub fn get(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}
impl Middleware for RequestCount {
    fn handle(&self, _: RouteInfo<'_>, next: Next<'_>) -> Reply {
        self.0.fetch_add(1, Ordering::Relaxed);
        next.run()
    }
}

#[derive(Default)]
pub struct Application {
    pub(crate) routes: BTreeMap<String, Box<dyn Handler>>,
    layers: Vec<Box<dyn Middleware>>,
}

impl Application {
    pub fn mount(
        &mut self,
        path: &str,
        handler: impl Handler + 'static,
    ) -> Result<(), &'static str> {
        let valid = path.strip_prefix('/').is_some_and(|s| {
            s.split('/').all(|segment| {
                !matches!(segment, "" | "." | "..")
                    && segment
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
            })
        });
        if !valid || path == "/openapi.json" {
            return Err("Expected a literal application path");
        }
        if self.routes.contains_key(path)
            || self
                .routes
                .values()
                .any(|route| route.operation().name() == handler.operation().name())
        {
            return Err("Duplicate path or operation ID");
        }
        self.routes.insert(path.to_owned(), Box::new(handler));
        Ok(())
    }

    pub fn layer(&mut self, layer: impl Middleware + 'static) {
        self.layers.push(Box::new(layer))
    }

    pub fn contains(&self, path: &str) -> bool {
        self.routes.contains_key(path)
    }

    pub fn dispatch(&self, path: &str, bytes: &[u8]) -> Reply {
        let Some(handler) = self.routes.get(path) else {
            return Reply::NotFound;
        };
        let request = match decode(bytes) {
            Ok(data) => data,
            Err(reply) => return reply,
        };
        let info = RouteInfo {
            path,
            operation: handler.operation().name(),
        };
        Next {
            info,
            layers: &self.layers,
            handler: handler.as_ref(),
            request,
        }
        .run()
    }
}

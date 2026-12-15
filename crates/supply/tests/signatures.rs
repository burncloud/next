use core::future::Future;
use core::pin::pin;
use core::task::{Context, Poll, Waker};

use kernel::model::ModelId;

use supply::errors::{CatalogError, CatalogRejection};
use supply::model::{ChannelId, ModelRoute};
use supply::ports::{Catalog, Listings};

fn poll_once<T>(future: impl Future<Output = T>) -> Option<T> {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    match future.as_mut().poll(&mut context) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

struct Exact;

impl Catalog for Exact {
    type Error = ();

    fn lookup(
        &self,
        model: &ModelId,
    ) -> impl Future<Output = Result<ModelRoute, CatalogError<Self::Error>>> + Send {
        let route = if model.0 == "gpt-4o-mini" {
            Ok(ModelRoute::new(
                model.clone(),
                ChannelId::new(String::from("ch-openai")),
                model.clone(),
            ))
        } else {
            Err(CatalogError::Rejected(CatalogRejection::UnknownModel))
        };
        core::future::ready(route)
    }
}

fn rejection_code(reason: CatalogRejection) -> u8 {
    match reason {
        CatalogRejection::UnknownModel => 0,
        _ => panic!("unrecognized contract variant"),
    }
}

#[test]
fn lookup_returns_the_channel_for_an_exact_model() {
    let catalog = Exact;
    let model = ModelId::new(String::from("gpt-4o-mini"));
    assert_eq!(
        poll_once(catalog.lookup(&model)),
        Some(Ok(ModelRoute::new(
            model.clone(),
            ChannelId::new(String::from("ch-openai")),
            model.clone()
        )))
    );
    assert_ne!(
        ChannelId::new(String::from("ch-openai")),
        ChannelId::new(String::from("ch-other"))
    );
    assert_eq!(rejection_code(CatalogRejection::UnknownModel), 0);
    assert!(matches!(
        CatalogError::<()>::Storage(()),
        CatalogError::Storage(())
    ));
}

#[test]
fn lookup_rejects_unknown_prefix_and_case() {
    let catalog = Exact;
    let unknown = [
        ModelId::new(String::from("gpt-4o")),
        ModelId::new(String::from("gpt-4o-mini-2024")),
        ModelId::new(String::from("GPT-4o-mini")),
        ModelId::new(String::new()),
    ];
    for model in &unknown {
        assert_eq!(
            poll_once(catalog.lookup(model)),
            Some(Err(CatalogError::Rejected(CatalogRejection::UnknownModel)))
        );
    }
    assert_ne!(
        ModelId::new(String::from("gpt-4o-mini")),
        ModelId::new(String::from("GPT-4o-mini"))
    );
}

#[test]
fn channel_id_is_the_kernel_id_and_matches_exactly() {
    let openai = ChannelId::new(String::from("ch-openai"));
    let same = kernel::model::ChannelId::new(String::from("ch-openai"));
    assert_eq!(
        core::any::TypeId::of::<ChannelId>(),
        core::any::TypeId::of::<kernel::model::ChannelId>()
    );
    assert_eq!(openai, same);
    assert_ne!(openai, ChannelId::new(String::from("CH-openai")));
    assert_ne!(openai, ChannelId::new(String::from("ch-other")));
}

impl Listings for Exact {
    type Error = ();

    fn channels(
        &self,
        model: &ModelId,
    ) -> impl Future<Output = Result<Vec<ModelRoute>, CatalogError<Self::Error>>> + Send {
        let routes = if model.0 == "gpt-4o-mini" {
            Ok(["ch-openai", "ch-azure"]
                .into_iter()
                .map(|channel| {
                    ModelRoute::new(
                        model.clone(),
                        ChannelId::new(String::from(channel)),
                        ModelId::new(format!("{channel}/{}", model.0)),
                    )
                })
                .collect())
        } else {
            Err(CatalogError::Rejected(CatalogRejection::UnknownModel))
        };
        core::future::ready(routes)
    }
}

#[test]
fn channels_lists_every_listed_channel_for_an_exact_model() {
    let catalog = Exact;
    let model = ModelId::new(String::from("gpt-4o-mini"));
    let routes = poll_once(catalog.channels(&model));
    assert!(matches!(
        routes,
        Some(Ok(ref listed))
            if listed.len() == 2
                && listed.iter().all(|route| route.model == model && route.upstream_model != model)
    ));
    assert_eq!(
        poll_once(catalog.channels(&ModelId::new(String::from("GPT-4o-mini")))),
        Some(Err(CatalogError::Rejected(CatalogRejection::UnknownModel)))
    );
}

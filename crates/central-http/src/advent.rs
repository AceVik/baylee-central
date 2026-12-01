//! Gateway-attested Advent door completion route (`POST /v1/advent/complete`).
use super::{
    in_flight::Client,
    native::{accepts_mat_framing, failure, origin, single_headers},
    unplaced::Unplaced,
};
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{Extensions, HeaderMap, header},
    response::{IntoResponse, Response},
    routing::post,
};
use central_api::{
    Error, Token,
    advent::{GatewayComplete, GatewayCompleted, MAX_COMPLETE_BYTES},
};
use central_identity::IdentityService;
use std::{future::Future, sync::Arc};

/// Service boundary for gateway-attested Advent completion.
pub(crate) trait AdventComplete: Send + Sync + 'static {
    /// Verify `bearer` matches the configured official bridge credential before parsing body bytes.
    fn require_bridge(&self, bearer: &Token) -> Result<(), Error>;

    /// Record an official-gateway-attested win and grant its permanent Advent reward.
    fn complete(
        &self,
        bearer: &Token,
        completion: GatewayComplete,
    ) -> impl Future<Output = Result<GatewayCompleted, Error>> + Send;
}

impl AdventComplete for IdentityService {
    fn require_bridge(&self, bearer: &Token) -> Result<(), Error> {
        IdentityService::require_bridge(self, bearer)
    }

    fn complete(
        &self,
        bearer: &Token,
        completion: GatewayComplete,
    ) -> impl Future<Output = Result<GatewayCompleted, Error>> + Send {
        self.complete_advent_door(bearer, completion)
    }
}

struct Desk<A> {
    service: Arc<A>,
    unplaced: Option<Arc<Unplaced>>,
}

/// Mount `POST /v1/advent/complete` on the native protocol router.
pub(crate) fn router<A: AdventComplete, S: Clone + Send + Sync + 'static>(
    service: Arc<A>,
    unplaced: Option<Arc<Unplaced>>,
) -> Router<S> {
    Router::new()
        .route("/v1/advent/complete", post(complete::<A>))
        .with_state(Arc::new(Desk { service, unplaced }))
}

async fn complete<A: AdventComplete>(
    State(desk): State<Arc<Desk<A>>>,
    extensions: Extensions,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let _: Option<Client> = origin(&extensions, desk.unplaced.as_deref());
    match process(&*desk.service, &headers, &body).await {
        Ok(bytes) => ([(header::CONTENT_TYPE, "application/json")], bytes).into_response(),
        Err(error) => failure(error),
    }
}

async fn process<A: AdventComplete>(
    service: &A,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Vec<u8>, Error> {
    single_headers(headers, "application/json")?;
    let auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .ok_or(Error::Rejected)?;
    let token = Token::from_bearer(auth)?;
    service.require_bridge(&token)?;
    if body.len() > MAX_COMPLETE_BYTES {
        return Err(Error::Rejected);
    }
    let completion: GatewayComplete = central_api::decode(body)?;
    completion.validate()?;
    let mut completed = service.complete(&token, completion).await?;
    if !accepts_mat_framing(headers) {
        completed.omit_framing();
    }
    central_api::encode(&completed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        boundary::{REJECTED, with_routes},
        native::protocol,
    };
    use axum::{
        body::{Body, to_bytes},
        http::{HeaderValue, Request as HttpRequest, StatusCode},
        middleware,
    };
    use central_api::{
        PROTOCOL_HEADER, PROTOCOL_VERSION,
        advent::{
            DoorState, Finish, Kind, Mime, Reward, Text,
            framing::{CAPABILITY_HEADER, MatFraming},
        },
    };
    use std::sync::Mutex;
    use tower::ServiceExt;

    const HOST: &str = "127.0.0.1:28780";

    #[derive(Default)]
    struct Stand {
        calls: Mutex<Vec<GatewayComplete>>,
        outcome: Mutex<Option<Error>>,
    }

    fn bridge() -> Token {
        Token::from_secret_bytes(zeroize::Zeroizing::new([0xaa; 32]))
    }

    fn registered() -> Token {
        Token::from_secret_bytes(zeroize::Zeroizing::new([0xbb; 32]))
    }

    fn sample_reward() -> Reward {
        Reward {
            id: [3; 16],
            kind: Kind::Playmat,
            title: Text {
                de: "Wintermatte".into(),
                en: "Winter mat".into(),
            },
            asset: central_api::advent::AssetMeta {
                mat_framing: Some(MatFraming::default()),
                tier: Finish::Finale,
                digest: [9; 32],
                size: 128,
                mime: Mime::Webp,
                width: 1024,
                height: 512,
            },
            year: 2026,
            door: 24,
            earned_at: 1_700_000_000,
        }
    }

    impl AdventComplete for Stand {
        fn require_bridge(&self, bearer: &Token) -> Result<(), Error> {
            if bearer.digest() == bridge().digest() {
                Ok(())
            } else {
                Err(Error::Rejected)
            }
        }

        fn complete(
            &self,
            bearer: &Token,
            completion: GatewayComplete,
        ) -> impl Future<Output = Result<GatewayCompleted, Error>> + Send {
            let result = self.require_bridge(bearer).and_then(|()| {
                self.calls.lock().unwrap().push(completion);
                if let Some(error) = *self.outcome.lock().unwrap() {
                    return Err(error);
                }
                Ok(GatewayCompleted {
                    door_state: DoorState::Claimed,
                    reward: sample_reward(),
                })
            });
            std::future::ready(result)
        }
    }

    fn app(stand: Arc<Stand>) -> Router {
        with_routes(
            HeaderValue::from_static(HOST),
            central_api::MAX_WIRE_BYTES,
            8,
            router(stand, None).layer(middleware::from_fn(protocol)),
        )
    }

    fn req(bearer: Option<&str>, body: Vec<u8>) -> HttpRequest<Body> {
        let mut builder = HttpRequest::post("/v1/advent/complete")
            .header(header::HOST, HOST)
            .header(header::CONTENT_TYPE, "application/json")
            .header(PROTOCOL_HEADER, PROTOCOL_VERSION);
        if let Some(auth) = bearer {
            builder = builder.header(header::AUTHORIZATION, auth);
        }
        builder.body(Body::from(body)).unwrap()
    }

    fn payload(door: u8) -> Vec<u8> {
        central_api::encode(&GatewayComplete {
            account_id: [5; 16],
            year: 2026,
            door,
        })
        .unwrap()
    }

    #[tokio::test]
    async fn enforces_protocol_and_bridge_authentication_before_body() {
        let stand = Arc::new(Stand::default());
        let app = app(Arc::clone(&stand));

        // Missing protocol header -> 426 before touching service.
        let no_proto = HttpRequest::post("/v1/advent/complete")
            .header(header::HOST, HOST)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::AUTHORIZATION, bridge().bearer().as_str())
            .body(Body::from(payload(1)))
            .unwrap();
        assert_eq!(
            app.clone()
                .oneshot(no_proto)
                .await
                .unwrap()
                .status()
                .as_u16(),
            426
        );

        // Unauthenticated, JWT-like bearer, report token, and registered gateway token -> 401.
        let bad_auths = [
            None,
            Some("Bearer header.payload.sig".to_owned()),
            Some("Bearer brt_0123456789abcdef".to_owned()),
            Some(registered().bearer().to_string()),
        ];
        for auth in bad_auths {
            let response = app
                .clone()
                .oneshot(req(auth.as_deref(), b"{invalid-json".to_vec()))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
            let bytes = to_bytes(response.into_body(), 256).await.unwrap();
            assert_eq!(&bytes[..], REJECTED.as_bytes());
        }
        assert!(stand.calls.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn validates_payload_maps_conflicts_and_respects_mat_framing_capability() {
        let stand = Arc::new(Stand::default());
        let app = app(Arc::clone(&stand));
        let auth = bridge().bearer();

        // Malformed / unknown field / invalid door / oversized body -> 401 without hitting store.
        let bad_bodies = [
            br#"{"account_id":[5,5,5,5,5,5,5,5,5,5,5,5,5,5,5,5],"year":2026,"door":1,"extra":1}"#
                .to_vec(),
            payload(0),
            payload(25),
            vec![b' '; MAX_COMPLETE_BYTES + 1],
        ];
        for body in bad_bodies {
            let response = app
                .clone()
                .oneshot(req(Some(auth.as_str()), body))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }
        assert!(stand.calls.lock().unwrap().is_empty());

        // Without mat-framing header: succeeds with 200 and strips mat_framing.
        let response = app
            .clone()
            .oneshot(req(Some(auth.as_str()), payload(24)))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
        let plain: GatewayCompleted = central_api::decode(&bytes).unwrap();
        assert_eq!(plain.door_state, DoorState::Claimed);
        assert!(plain.reward.asset.mat_framing.is_none());

        // With mat-framing header: preserves mat_framing.
        let mut with_framing = req(Some(auth.as_str()), payload(24));
        with_framing
            .headers_mut()
            .insert(CAPABILITY_HEADER, HeaderValue::from_static("1"));
        let response = app.clone().oneshot(with_framing).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
        let framed: GatewayCompleted = central_api::decode(&bytes).unwrap();
        assert!(framed.reward.asset.mat_framing.is_some());

        // Conflict / Busy / Unavailable map cleanly to 409 / 429 / 503.
        for (error, status) in [
            (Error::Conflict, StatusCode::CONFLICT),
            (Error::Busy, StatusCode::TOO_MANY_REQUESTS),
            (Error::Unavailable, StatusCode::SERVICE_UNAVAILABLE),
        ] {
            *stand.outcome.lock().unwrap() = Some(error);
            let response = app
                .clone()
                .oneshot(req(Some(auth.as_str()), payload(1)))
                .await
                .unwrap();
            assert_eq!(response.status(), status);
        }
    }
}

use core::cmp::Ordering;
use core::future::Future;
use core::pin::pin;
use core::task::{Context, Poll, Waker};

use billing::model::{ModelUsage, TokenUsage};
use kernel::model::{ChannelId, Currency, CustomerType, ModelId, Money};
use router::model::{
    ChannelCandidate, ChannelMetrics, ModelAverages, NoResponse, Prepared, UpstreamReply,
};
use router::ports::{Adapter, ByteStream, ChannelRanker, Upstream, UsageMeter};

fn poll_once<T>(future: impl Future<Output = T>) -> Option<T> {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    match future.as_mut().poll(&mut context) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

const USAGE: TokenUsage = TokenUsage {
    input_tokens: 3,
    cached_input_tokens: 5,
    output_tokens: 7,
};

#[derive(Debug, PartialEq, Eq)]
struct Meter {
    seen: Vec<u8>,
    failed: bool,
}

impl UsageMeter for Meter {
    type Error = ();

    fn feed(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        self.seen.extend_from_slice(bytes);
        if self.failed || bytes.contains(&b'!') {
            self.failed = true;
            return Err(());
        }
        Ok(())
    }

    fn ended(&self) -> bool {
        self.seen.ends_with(b"$")
    }

    fn finish(self) -> Result<TokenUsage, Self::Error> {
        if self.failed || !self.ended() {
            return Err(());
        }
        Ok(USAGE)
    }
}

fn skip_ws(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && matches!(bytes[index], b' ' | b'\t' | b'\n' | b'\r') {
        index += 1;
    }
    index
}

fn scan_string(bytes: &[u8], open_quote: usize) -> Option<usize> {
    if bytes.get(open_quote) != Some(&b'"') {
        return None;
    }
    let mut index = open_quote + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => {
                if index + 1 >= bytes.len() {
                    return None;
                }
                index += 2;
            }
            b'"' => return Some(index + 1),
            _ => index += 1,
        }
    }
    None
}

fn find_top_level_model_value(body: &[u8]) -> Option<(usize, usize)> {
    const MODEL_KEY: &[u8] = b"\"model\"";
    let mut index = skip_ws(body, 0);
    if body.get(index) != Some(&b'{') {
        return None;
    }
    let mut depth = 1_usize;
    index += 1;
    while index < body.len() && depth > 0 {
        match body[index] {
            b'{' | b'[' => {
                depth = depth.saturating_add(1);
                index += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                index += 1;
            }
            b'"' => {
                let end = scan_string(body, index)?;
                if depth == 1 && &body[index..end] == MODEL_KEY {
                    let colon = skip_ws(body, end);
                    if body.get(colon) == Some(&b':') {
                        let value_open = skip_ws(body, colon + 1);
                        let value_end = scan_string(body, value_open)?;
                        return Some((value_open + 1, value_end - 1));
                    }
                }
                index = end;
            }
            _ => index += 1,
        }
    }
    None
}

struct Stub;

impl Adapter for Stub {
    type Error = ();
    type Meter = Meter;

    fn prepare(&self, body: &[u8]) -> Result<Prepared<Self::Meter>, Self::Error> {
        if body.is_empty() {
            return Err(());
        }
        Ok(Prepared {
            limit: ModelUsage {
                model: ModelId(String::from("m")),
                tokens: USAGE,
            },
            upstream_body: body.to_vec(),
            streaming: true,
            meter: Meter {
                seen: Vec::new(),
                failed: false,
            },
        })
    }

    fn rewrite_model(
        &self,
        upstream_body: &[u8],
        upstream_model: &ModelId,
    ) -> Result<Vec<u8>, Self::Error> {
        let (start, end) = find_top_level_model_value(upstream_body).ok_or(())?;
        let mut rewritten = upstream_body[..start].to_vec();
        rewritten.extend_from_slice(upstream_model.0.as_bytes());
        rewritten.extend_from_slice(&upstream_body[end..]);
        Ok(rewritten)
    }
}

struct Chunks(Vec<Vec<u8>>);

impl ByteStream for Chunks {
    type Error = ();

    fn next_chunk(&mut self) -> impl Future<Output = Option<Result<Vec<u8>, Self::Error>>> + Send {
        let next = if self.0.is_empty() {
            None
        } else {
            Some(Ok(self.0.remove(0)))
        };
        core::future::ready(next)
    }
}

impl Upstream for Stub {
    type Error = ();
    type Body = Chunks;

    fn no_response(&self, _error: &Self::Error) -> NoResponse {
        NoResponse::TimedOut
    }

    fn call(
        &self,
        _channel: &ChannelId,
        body: Vec<u8>,
        streaming: bool,
    ) -> impl Future<Output = Result<UpstreamReply<Self::Body>, Self::Error>> + Send {
        let reply = if streaming {
            Ok(UpstreamReply {
                status: 200,
                body: Chunks(body.chunks(2).map(<[u8]>::to_vec).collect()),
            })
        } else {
            Err(())
        };
        core::future::ready(reply)
    }
}

fn run(body: &[u8]) -> (Vec<u8>, Result<TokenUsage, ()>) {
    let stub = Stub;
    let Ok(prepared) = stub.prepare(body) else {
        return (Vec::new(), Err(()));
    };
    let mut meter = prepared.meter;
    let ch = channel("ch-a");
    let Some(Ok(mut reply)) = poll_once(stub.call(&ch, prepared.upstream_body, prepared.streaming))
    else {
        return (Vec::new(), Err(()));
    };
    let mut forwarded = Vec::new();
    while let Some(Some(Ok(chunk))) = poll_once(reply.body.next_chunk()) {
        let _fed = meter.feed(&chunk);
        forwarded.extend_from_slice(&chunk);
    }
    (forwarded, meter.finish())
}

#[test]
fn prepare_returns_limit_body_and_meter() {
    let stub = Stub;
    assert_eq!(stub.prepare(b""), Err(()));
    let prepared = stub.prepare(b"{}");
    assert_eq!(
        prepared.map(|p| (p.limit, p.upstream_body, p.streaming)),
        Ok((
            ModelUsage {
                model: ModelId(String::from("m")),
                tokens: USAGE,
            },
            b"{}".to_vec(),
            true,
        ))
    );
}

#[test]
fn upstream_reply_carries_status_and_stream() {
    let stub = Stub;
    assert!(matches!(
        poll_once(stub.call(&channel("ch-a"), b"x".to_vec(), false)),
        Some(Err(()))
    ));
    let reply = poll_once(stub.call(&channel("ch-a"), b"abc".to_vec(), true));
    assert!(matches!(reply, Some(Ok(UpstreamReply { status: 200, .. }))));
}

#[test]
fn meter_reads_usage_across_chunks_after_normal_end() {
    assert_eq!(run(b"data$"), (b"data$".to_vec(), Ok(USAGE)));
}

#[test]
fn meter_error_does_not_stop_forwarding() {
    assert_eq!(run(b"d!ta$"), (b"d!ta$".to_vec(), Err(())));
}

#[test]
fn meter_without_end_marker_fails() {
    let mut meter = Meter {
        seen: Vec::new(),
        failed: false,
    };
    assert_eq!(meter.feed(b"data"), Ok(()));
    assert!(!meter.ended());
    assert_eq!(meter.finish(), Err(()));
}

fn channel(name: &str) -> ChannelId {
    ChannelId(String::from(name))
}

struct Ranker;

const fn stable(metrics: &ChannelMetrics) -> bool {
    metrics.requests >= 20 && metrics.failures * 100 <= metrics.requests
}

fn fast(metrics: &ChannelMetrics, averages: &ModelAverages) -> bool {
    matches!(
        (metrics.output_tokens_per_second, averages.output_tokens_per_second),
        (Some(own), Some(mean)) if own >= mean
    )
}

fn responsive(metrics: &ChannelMetrics, averages: &ModelAverages) -> bool {
    matches!(
        (metrics.ttft_p50_millis, averages.ttft_p50_millis),
        (Some(own), Some(mean)) if own <= mean
    )
}

fn qualifies(
    customer: CustomerType,
    tier: usize,
    metrics: &ChannelMetrics,
    averages: &ModelAverages,
) -> bool {
    match (customer, tier) {
        (CustomerType::Cheapest, _) | (_, 2..) => true,
        (CustomerType::Stable, 0) => stable(metrics) && fast(metrics, averages),
        (CustomerType::Quality, 0) => {
            stable(metrics) && responsive(metrics, averages) && fast(metrics, averages)
        }
        (_, _) => stable(metrics),
    }
}

fn missing_last(a: Option<u64>, b: Option<u64>, higher_first: bool) -> Ordering {
    match (a, b) {
        (Some(left), Some(right)) if higher_first => right.cmp(&left),
        (Some(left), Some(right)) => left.cmp(&right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

impl ChannelRanker for Ranker {
    fn rank(
        &self,
        customer: CustomerType,
        _model: &ModelId,
        candidates: &[ChannelCandidate],
        averages: &ModelAverages,
    ) -> Vec<ChannelId> {
        let mut pool: Vec<&ChannelCandidate> = candidates.iter().collect();
        for tier in 0..3 {
            let kept: Vec<&ChannelCandidate> = candidates
                .iter()
                .filter(|c| qualifies(customer, tier, &c.metrics, averages))
                .collect();
            if !kept.is_empty() {
                pool = kept;
                break;
            }
        }
        pool.sort_by(|a, b| {
            let order = if customer == CustomerType::Quality {
                missing_last(a.metrics.ttft_p50_millis, b.metrics.ttft_p50_millis, false).then(
                    missing_last(
                        a.metrics.output_tokens_per_second,
                        b.metrics.output_tokens_per_second,
                        true,
                    ),
                )
            } else {
                a.price.minor_units.cmp(&b.price.minor_units)
            };
            order.then_with(|| a.channel.0.cmp(&b.channel.0))
        });
        pool.into_iter().map(|c| c.channel.clone()).collect()
    }
}

fn candidate(
    name: &str,
    price: u64,
    (requests, failures): (u64, u64),
    (ttft, speed): (u64, u64),
) -> ChannelCandidate {
    ChannelCandidate {
        channel: channel(name),
        price: Money {
            currency: Currency::Usd,
            minor_units: price,
        },
        metrics: ChannelMetrics {
            requests,
            failures,
            ttft_p50_millis: Some(ttft),
            output_tokens_per_second: Some(speed),
        },
    }
}

fn rank(customer: CustomerType, candidates: &[ChannelCandidate]) -> Vec<String> {
    let averages = ModelAverages {
        ttft_p50_millis: Some(500),
        output_tokens_per_second: Some(50),
    };
    Ranker
        .rank(customer, &ModelId(String::from("m")), candidates, &averages)
        .into_iter()
        .map(|id| id.0)
        .collect()
}

#[test]
fn rank_orders_by_customer_type_with_the_documented_fallbacks() {
    let pool = [
        candidate("cheap-flaky", 1, (100, 10), (900, 20)),
        candidate("mid-slow", 2, (100, 0), (800, 30)),
        candidate("mid-fast", 3, (100, 0), (700, 60)),
        candidate("best", 9, (100, 0), (100, 90)),
        candidate("unknown", 0, (5, 0), (50, 99)),
    ];
    assert_eq!(
        rank(CustomerType::Cheapest, &pool),
        ["unknown", "cheap-flaky", "mid-slow", "mid-fast", "best"]
    );
    assert_eq!(rank(CustomerType::Stable, &pool), ["mid-fast", "best"]);
    assert_eq!(rank(CustomerType::Quality, &pool), ["best"]);
    assert_eq!(
        rank(CustomerType::Quality, &pool[..3]),
        ["mid-fast", "mid-slow"]
    );
    assert_eq!(rank(CustomerType::Stable, &pool[..1]), ["cheap-flaky"]);
    assert_eq!(rank(CustomerType::Stable, &[]), Vec::<String>::new());
}

fn without_metrics(mut candidate: ChannelCandidate, ttft: bool, speed: bool) -> ChannelCandidate {
    if ttft {
        candidate.metrics.ttft_p50_millis = None;
    }
    if speed {
        candidate.metrics.output_tokens_per_second = None;
    }
    candidate
}

#[test]
fn rank_puts_missing_metrics_last_and_breaks_ties_by_channel_id() {
    let tied = [
        candidate("b", 5, (100, 0), (100, 90)),
        candidate("a", 5, (100, 0), (100, 90)),
        candidate("c", 1, (100, 0), (100, 90)),
    ];
    assert_eq!(rank(CustomerType::Cheapest, &tied), ["c", "a", "b"]);
    assert_eq!(rank(CustomerType::Stable, &tied), ["c", "a", "b"]);
    assert_eq!(rank(CustomerType::Quality, &tied), ["a", "b", "c"]);

    let pool = [
        without_metrics(candidate("no-ttft", 1, (100, 0), (900, 80)), true, false),
        without_metrics(candidate("no-speed", 1, (100, 0), (300, 80)), false, true),
        candidate("slow-ttft", 9, (100, 0), (700, 30)),
        candidate("fast-ttft", 9, (100, 0), (200, 20)),
        without_metrics(candidate("none-at-all", 0, (100, 0), (1, 1)), true, true),
    ];
    assert_eq!(
        rank(CustomerType::Quality, &pool[..2]),
        ["no-speed", "no-ttft"]
    );
    assert_eq!(
        rank(CustomerType::Quality, &pool),
        [
            "fast-ttft",
            "no-speed",
            "slow-ttft",
            "no-ttft",
            "none-at-all"
        ]
    );
    let equal_ttft = [
        without_metrics(candidate("a-no-speed", 1, (100, 0), (300, 80)), false, true),
        candidate("b-slow", 1, (100, 0), (300, 10)),
    ];
    assert_eq!(
        rank(CustomerType::Quality, &equal_ttft),
        ["b-slow", "a-no-speed"]
    );
    let qualified = [
        candidate("good-b", 9, (100, 0), (100, 90)),
        candidate("good-a", 9, (100, 0), (100, 90)),
        without_metrics(candidate("gap", 0, (100, 0), (100, 90)), false, true),
    ];
    assert_eq!(
        rank(CustomerType::Quality, &qualified),
        ["good-a", "good-b"]
    );
}

#[test]
fn rewrite_model_changes_only_the_model_and_failures_are_classified() {
    let stub = Stub;
    let upstream = ModelId(String::from("vendor/m"));
    assert_eq!(
        stub.rewrite_model(br#"{"model":"m","stream":true}"#, &upstream),
        Ok(br#"{"model":"vendor/m","stream":true}"#.to_vec())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"tools":{"model":"nested"},"model":"m"}"#, &upstream),
        Ok(br#"{"tools":{"model":"nested"},"model":"vendor/m"}"#.to_vec())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"tools":{"model":"nested"}}"#, &upstream),
        Err(())
    );
    assert_eq!(stub.rewrite_model(b"{}", &upstream), Err(()));
    assert_eq!(stub.rewrite_model(b"", &upstream), Err(()));
    assert_eq!(stub.no_response(&()), NoResponse::TimedOut);
    assert_ne!(NoResponse::TimedOut, NoResponse::ConnectFailed);
}

#[test]
fn rewrite_model_handles_braces_in_strings_and_json_whitespace() {
    let stub = Stub;
    let upstream = ModelId(String::from("vendor/m"));
    assert_eq!(
        stub.rewrite_model(br#"{"prompt":"{","model":"m"}"#, &upstream),
        Ok(br#"{"prompt":"{","model":"vendor/m"}"#.to_vec())
    );
    assert_eq!(
        stub.rewrite_model(
            br#"{"t":{"p":"\\\"}{","model":"n"},"model":"m"}"#,
            &upstream
        ),
        Ok(br#"{"t":{"p":"\\\"}{","model":"n"},"model":"vendor/m"}"#.to_vec())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"p":"\\","t":{"model":"n"},"model":"m"}"#, &upstream),
        Ok(br#"{"p":"\\","t":{"model":"n"},"model":"vendor/m"}"#.to_vec())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"tools":{"p":"}","model":"nested"}}"#, &upstream),
        Err(())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"model" : "m", "stream": true}"#, &upstream),
        Ok(br#"{"model" : "vendor/m", "stream": true}"#.to_vec())
    );
    assert_eq!(
        stub.rewrite_model(
            b"{\"t\": {\"model\": \"n\"}, \"model\"\t:\n\"m\"}",
            &upstream
        ),
        Ok(b"{\"t\": {\"model\": \"n\"}, \"model\"\t:\n\"vendor/m\"}".to_vec())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"alias": "model", "model": "m"}"#, &upstream),
        Ok(br#"{"alias": "model", "model": "vendor/m"}"#.to_vec())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"model" : 123, "stream": true}"#, &upstream),
        Err(())
    );
}

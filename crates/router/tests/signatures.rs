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

    fn generated_usage(&self) -> Option<TokenUsage> {
        let generated = self.seen.iter().filter(|&&byte| byte != b'$').count();
        let generated = u64::try_from(generated).ok()?;
        (generated > 0).then_some(TokenUsage {
            input_tokens: 3,
            cached_input_tokens: 0,
            output_tokens: generated,
        })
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

fn hex_value(byte: u8) -> Option<u16> {
    match byte {
        b'0'..=b'9' => Some(u16::from(byte - b'0')),
        b'a'..=b'f' => Some(u16::from(byte - b'a' + 10)),
        b'A'..=b'F' => Some(u16::from(byte - b'A' + 10)),
        _ => None,
    }
}

fn parse_hex4(bytes: &[u8], start: usize) -> Option<u16> {
    let slice = bytes.get(start..start + 4)?;
    let mut value = 0_u16;
    for &byte in slice {
        value = (value << 4) | hex_value(byte)?;
    }
    Some(value)
}

fn decode_unicode_escape(bytes: &[u8], start: usize) -> Option<(char, usize)> {
    let first = parse_hex4(bytes, start)?;
    let mut next = start + 4;
    let ch = if (0xd800..=0xdbff).contains(&first) {
        let rest = bytes.get(next..)?;
        if !rest.starts_with(b"\\u") {
            return None;
        }
        let second = parse_hex4(bytes, next + 2)?;
        if !(0xdc00..=0xdfff).contains(&second) {
            return None;
        }
        next += 6;
        let high = u32::from(first - 0xd800) << 10;
        let low = u32::from(second - 0xdc00);
        char::from_u32(0x1_0000 + (high | low))?
    } else if (0xdc00..=0xdfff).contains(&first) {
        return None;
    } else {
        char::from_u32(u32::from(first))?
    };
    Some((ch, next))
}

fn decode_json_string(bytes: &[u8], open_quote: usize) -> Option<(String, usize)> {
    if bytes.get(open_quote) != Some(&b'"') {
        return None;
    }
    let mut out = Vec::new();
    let mut index = open_quote + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => {
                let text = String::from_utf8(out).ok()?;
                return Some((text, index + 1));
            }
            0x00..=0x1f => return None,
            b'\\' => {
                let escaped = *bytes.get(index + 1)?;
                match escaped {
                    b'"' | b'\\' | b'/' => {
                        out.push(escaped);
                        index += 2;
                    }
                    b'b' => {
                        out.push(0x08);
                        index += 2;
                    }
                    b'f' => {
                        out.push(0x0c);
                        index += 2;
                    }
                    b'n' => {
                        out.push(b'\n');
                        index += 2;
                    }
                    b'r' => {
                        out.push(b'\r');
                        index += 2;
                    }
                    b't' => {
                        out.push(b'\t');
                        index += 2;
                    }
                    b'u' => {
                        let (ch, next) = decode_unicode_escape(bytes, index + 2)?;
                        let mut buf = [0_u8; 4];
                        out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        index = next;
                    }
                    _ => return None,
                }
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    None
}

fn escape_json_string(value: &str) -> Vec<u8> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = Vec::with_capacity(value.len());
    for &byte in value.as_bytes() {
        match byte {
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            0x08 => out.extend_from_slice(b"\\b"),
            0x0c => out.extend_from_slice(b"\\f"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            0x00..=0x1f => out.extend_from_slice(&[
                b'\\',
                b'u',
                b'0',
                b'0',
                HEX[usize::from(byte >> 4)],
                HEX[usize::from(byte & 0x0f)],
            ]),
            _ => out.push(byte),
        }
    }
    out
}

fn scan_number(bytes: &[u8], mut index: usize) -> Option<usize> {
    if bytes.get(index) == Some(&b'-') {
        index += 1;
    }
    match bytes.get(index) {
        Some(b'0') => index += 1,
        Some(b'1'..=b'9') => {
            index += 1;
            while bytes.get(index).is_some_and(u8::is_ascii_digit) {
                index += 1;
            }
        }
        _ => return None,
    }
    if bytes.get(index) == Some(&b'.') {
        index += 1;
        if !bytes.get(index).is_some_and(u8::is_ascii_digit) {
            return None;
        }
        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
        }
    }
    if matches!(bytes.get(index), Some(b'e' | b'E')) {
        index += 1;
        if matches!(bytes.get(index), Some(b'+' | b'-')) {
            index += 1;
        }
        if !bytes.get(index).is_some_and(u8::is_ascii_digit) {
            return None;
        }
        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
        }
    }
    Some(index)
}

fn scan_value(bytes: &[u8], index: usize) -> Option<usize> {
    let index = skip_ws(bytes, index);
    let rest = bytes.get(index..)?;
    match *rest.first()? {
        b'"' => decode_json_string(bytes, index).map(|(_, end)| end),
        b'{' => scan_object(bytes, index, false).map(|(_, end)| end),
        b'[' => scan_array(bytes, index),
        b't' => rest.starts_with(b"true").then_some(index + 4),
        b'f' => rest.starts_with(b"false").then_some(index + 5),
        b'n' => rest.starts_with(b"null").then_some(index + 4),
        b'-' | b'0'..=b'9' => scan_number(bytes, index),
        _ => None,
    }
}

fn scan_array(bytes: &[u8], open_bracket: usize) -> Option<usize> {
    let mut index = skip_ws(bytes, open_bracket + 1);
    if bytes.get(index) == Some(&b']') {
        return Some(index + 1);
    }
    loop {
        index = scan_value(bytes, index)?;
        index = skip_ws(bytes, index);
        match *bytes.get(index)? {
            b',' => index += 1,
            b']' => return Some(index + 1),
            _ => return None,
        }
    }
}

fn scan_object(
    bytes: &[u8],
    open_brace: usize,
    capture_model: bool,
) -> Option<(Option<(usize, usize)>, usize)> {
    let mut index = skip_ws(bytes, open_brace + 1);
    if bytes.get(index) == Some(&b'}') {
        return Some((None, index + 1));
    }
    let mut model_span = None;
    loop {
        index = skip_ws(bytes, index);
        let (key, key_end) = decode_json_string(bytes, index)?;
        let colon = skip_ws(bytes, key_end);
        if bytes.get(colon) != Some(&b':') {
            return None;
        }
        let value_start = skip_ws(bytes, colon + 1);
        if capture_model && key == "model" {
            if model_span.is_some() {
                return None;
            }
            let (_, value_end) = decode_json_string(bytes, value_start)?;
            model_span = Some((value_start + 1, value_end - 1));
            index = value_end;
        } else {
            index = scan_value(bytes, value_start)?;
        }
        index = skip_ws(bytes, index);
        match *bytes.get(index)? {
            b',' => index += 1,
            b'}' => return Some((model_span, index + 1)),
            _ => return None,
        }
    }
}

fn find_top_level_model_value(body: &[u8]) -> Option<(usize, usize)> {
    let start = skip_ws(body, 0);
    if body.get(start) != Some(&b'{') {
        return None;
    }
    let (model_span, end) = scan_object(body, start, true)?;
    if skip_ws(body, end) != body.len() {
        return None;
    }
    model_span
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
                model: ModelId::new(String::from("m")),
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
        rewritten.extend_from_slice(&escape_json_string(&upstream_model.0));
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
                model: ModelId::new(String::from("m")),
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
    ChannelId::new(String::from(name))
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
        price: Money::new(Currency::Usd, price),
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
        .rank(
            customer,
            &ModelId::new(String::from("m")),
            candidates,
            &averages,
        )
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
    let upstream = ModelId::new(String::from("vendor/m"));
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
    let upstream = ModelId::new(String::from("vendor/m"));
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

#[test]
fn rewrite_model_matches_json_escaped_model_key() {
    let stub = Stub;
    let upstream = ModelId::new(String::from("vendor/m"));
    assert_eq!(
        stub.rewrite_model(br#"{"\u006dodel":"m","stream":true}"#, &upstream),
        Ok(br#"{"\u006dodel":"vendor/m","stream":true}"#.to_vec())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"m\u006F\u0064el" : "m"}"#, &upstream),
        Ok(br#"{"m\u006F\u0064el" : "vendor/m"}"#.to_vec())
    );
    let nested_and_top = br#"{"tools":{"\u006dodel":"nested"},"\u006dodel":"m"}"#;
    let nested_and_top_ok = br#"{"tools":{"\u006dodel":"nested"},"\u006dodel":"vendor/m"}"#;
    assert_eq!(
        stub.rewrite_model(nested_and_top, &upstream),
        Ok(nested_and_top_ok.to_vec())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"tools":{"\u006dodel":"nested"}}"#, &upstream),
        Err(())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"model":"a","\u006dodel":"b"}"#, &upstream),
        Err(())
    );
    let with_surrogate = br#"{"emoji":"\uD83D\uDE00","\u006dodel":"m"}"#;
    let with_surrogate_ok = br#"{"emoji":"\uD83D\uDE00","\u006dodel":"vendor/m"}"#;
    assert_eq!(
        stub.rewrite_model(with_surrogate, &upstream),
        Ok(with_surrogate_ok.to_vec())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"bad":"\uD800","model":"m"}"#, &upstream),
        Err(())
    );
}

#[test]
fn rewrite_model_rejects_unclosed_or_malformed_object() {
    let stub = Stub;
    let upstream = ModelId::new(String::from("vendor/m"));
    assert_eq!(stub.rewrite_model(br#"{"model":"m""#, &upstream), Err(()));
    assert_eq!(
        stub.rewrite_model(br#"{"model":"m","stream":true"#, &upstream),
        Err(())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"model":"m","nested":{"a":1}"#, &upstream),
        Err(())
    );
    assert_eq!(stub.rewrite_model(br#"{"model":"m"]"#, &upstream), Err(()));
    assert_eq!(
        stub.rewrite_model(br#"{"model":"m"} trailing"#, &upstream),
        Err(())
    );
    assert_eq!(
        stub.rewrite_model(br#"{"model":"m","tail":"unterminated"#, &upstream),
        Err(())
    );
}

#[test]
fn rewrite_model_escapes_replacement_model_as_json_string() {
    let stub = Stub;
    let body = br#"{"model":"m","stream":true}"#;
    let special = ModelId::new(String::from("vendor/\"m\"\\n\n\t\r\x08\x0c\x01"));
    let expected = br#"{"model":"vendor/\"m\"\\n\n\t\r\b\f\u0001","stream":true}"#;
    assert_eq!(stub.rewrite_model(body, &special), Ok(expected.to_vec()));
    assert_eq!(
        stub.rewrite_model(expected, &ModelId::new(String::from("plain"))),
        Ok(br#"{"model":"plain","stream":true}"#.to_vec())
    );
    let utf8_model = ModelId::new(String::from("渠道/模型"));
    assert_eq!(
        stub.rewrite_model(body, &utf8_model),
        Ok(r#"{"model":"渠道/模型","stream":true}"#.as_bytes().to_vec())
    );
}

#[test]
fn meter_reports_generated_usage_when_output_was_seen() {
    let mut meter = Meter {
        seen: Vec::new(),
        failed: false,
    };
    assert_eq!(meter.generated_usage(), None);
    assert_eq!(meter.feed(b"$"), Ok(()));
    assert_eq!(meter.generated_usage(), None);
    let mut active = Meter {
        seen: Vec::new(),
        failed: false,
    };
    assert_eq!(active.feed(b"abc"), Ok(()));
    assert_eq!(
        active.generated_usage(),
        Some(TokenUsage {
            input_tokens: 3,
            cached_input_tokens: 0,
            output_tokens: 3,
        })
    );
    assert_eq!(active.finish(), Err(()));
}

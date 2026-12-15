use kernel::model::*;
use std::any::TypeId;
use std::collections::HashSet;

#[test]
fn identifiers_are_distinct_even_when_text_matches() {
    let types = [
        TypeId::of::<AccountId>(),
        TypeId::of::<CreditId>(),
        TypeId::of::<RequestId>(),
        TypeId::of::<KeyId>(),
        TypeId::of::<ModelId>(),
        TypeId::of::<ChannelId>(),
        TypeId::of::<PlatformId>(),
        TypeId::of::<NodeId>(),
        TypeId::of::<WorkloadId>(),
    ];
    assert_eq!(types.into_iter().collect::<HashSet<_>>().len(), types.len());
    assert_ne!(ModelId::new("A".into()), ModelId::new("a".into()));
    assert_ne!(ChannelId::new("A".into()), ChannelId::new("A ".into()));
    assert_ne!(PlatformId::new("a".into()), PlatformId::new("a/b".into()));
}

#[test]
fn balances_retain_sign_currency_and_exact_nanounits() {
    let amount = Money::new(Currency::Usd, MINOR_UNITS_PER_MAJOR);
    let negative = SignedMoney::new(amount.currency, -1);
    assert_eq!(amount.minor_units, 1_000_000_000_u64);
    assert_eq!(negative.minor_units, -1_i64);
    assert_ne!(amount, {
        let mut updated = amount;
        updated.currency = Currency::Cny;
        updated
    });
    assert_eq!(
        {
            let mut updated = negative;
            updated.minor_units = i64::MIN;
            updated
        }
        .minor_units,
        i64::MIN
    );
}

#[test]
fn windows_and_reassignment_do_not_change_workload_identity() {
    let period = Period::new(UnixMillis::new(0), UnixMillis::new(1));
    assert!(period.start < period.end);
    let before = Assignment::new(
        AccountId::new("a".into()),
        WorkloadId::new("w".into()),
        NodeId::new("n".into()),
        LeaseEpoch::new(5),
    );
    let after = {
        let mut updated = before.clone();
        updated.epoch = LeaseEpoch::new(6);
        updated
    };
    assert_ne!(before, after);
    assert_eq!(before.workload, after.workload);
    assert_ne!(ArtifactDigest::new([0; 32]), ArtifactDigest::new([1; 32]));
    for choice in [
        CustomerType::Cheapest,
        CustomerType::Stable,
        CustomerType::Quality,
    ] {
        match choice {
            CustomerType::Cheapest | CustomerType::Stable | CustomerType::Quality => {}
            _ => panic!("unrecognized routing preference"),
        }
    }
}

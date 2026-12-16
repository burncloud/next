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
    assert_ne!(ModelId("A".into()), ModelId("a".into()));
    assert_ne!(ChannelId("A".into()), ChannelId("A ".into()));
    assert_ne!(PlatformId("a".into()), PlatformId("a/b".into()));
}

#[test]
fn balances_retain_sign_currency_and_exact_nanounits() {
    let amount = Money {
        currency: Currency::Usd,
        minor_units: MINOR_UNITS_PER_MAJOR,
    };
    let negative = SignedMoney {
        currency: amount.currency,
        minor_units: -1,
    };
    assert_eq!(amount.minor_units, 1_000_000_000_u64);
    assert_eq!(negative.minor_units, -1_i64);
    assert_ne!(
        amount,
        Money {
            currency: Currency::Cny,
            ..amount
        }
    );
    assert_eq!(
        SignedMoney {
            minor_units: i64::MIN,
            ..negative
        }
        .minor_units,
        i64::MIN
    );
}

#[test]
fn windows_and_reassignment_do_not_change_workload_identity() {
    let period = Period {
        start: UnixMillis(0),
        end: UnixMillis(1),
    };
    assert!(period.start < period.end);
    let before = Assignment {
        account: AccountId("a".into()),
        node: NodeId("n".into()),
        workload: WorkloadId("w".into()),
        epoch: LeaseEpoch(5),
    };
    let after = Assignment {
        epoch: LeaseEpoch(6),
        ..before.clone()
    };
    assert_ne!(before, after);
    assert_eq!(before.workload, after.workload);
    assert_ne!(ArtifactDigest([0; 32]), ArtifactDigest([1; 32]));
    for choice in [
        CustomerType::Cheapest,
        CustomerType::Stable,
        CustomerType::Quality,
    ] {
        match choice {
            CustomerType::Cheapest | CustomerType::Stable | CustomerType::Quality => {}
        }
    }
}

# Fundraiser (Pinocchio)

A rewrite of the Day 8 Anchor fundraiser program using [Pinocchio](https://github.com/anza-xyz/pinocchio), a zero dependency, zero copy library for Solana programs. Same on-chain behavior as the Anchor version, written without any framework macros.

Program ID: `38wNcA1owjZS1nrSG6GveNrw47ztjpLjbHJxvnqEisxV`

## Instructions

| Disc | Instruction | Data | What it does |
|------|-------------|------|--------------|
| 0 | initialize | amount u64, duration u8 | Creates the fundraiser PDA and its token vault |
| 1 | contribute | amount u64 | Moves tokens into the vault, tracks per contributor totals |
| 2 | check_contributions | none | Pays the maker if the target was met, closes the fundraiser |
| 3 | refund | none | Returns a contribution after a failed raise, closes the contributor account |

## Accounts

- `Fundraiser` PDA, seeds `[b"fundraiser", maker]`, 90 bytes
- `Contributor` PDA, seeds `[b"contributor", fundraiser, contributor]`, 8 bytes
- Vault, the canonical associated token account owned by the fundraiser PDA

## Rules

- Raise target must be above 3^decimals of the mint
- One contribution and one contributor are both capped at 10% of the target
- Minimum contribution is one whole token
- Contribute only before the deadline, refund only after it
- Refund only when the target was not met, payout only when it was

## Differences from the Anchor version

Two bugs were fixed during the port

1. The contribute deadline check was inverted, it only allowed contributing after the fundraiser ended. Refund had the mirror image bug. Both are now consistent, contribute before the deadline, refund after
2. The minimum contribution check used `1^decimals` which is always 1, so it never rejected anything. It is now one whole token

One hardening improvement was added

3. The vault is created with `CreateIdempotent`, so nobody can block a fundraiser by creating the vault ATA ahead of time

## Build and test

```
cargo build-sbf
cargo test
```

`cargo build-sbf` must run first, the integration tests load `target/deploy/fundraiser_pinocchio.so` into LiteSVM.

## Layout

```
src/
  lib.rs              entrypoint, program id, instruction dispatch
  constants.rs        shared business constants
  errors.rs           error enum mapped to ProgramError::Custom
  state/              zero copy account structs with load helpers
  instructions/       one file per instruction plus the shared vault check
tests/
  common/mod.rs       LiteSVM setup, fixtures, instruction builders
  *.rs                one integration test file per instruction
```

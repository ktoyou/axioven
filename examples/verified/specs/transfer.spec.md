# Transfer money between two accounts

## Purpose

An account holder can move money to another account without spending funds set aside as a reserve.

## Behavior

On success the sender sees a lower balance and the recipient sees an equal increase. The receipt shows both updated accounts. If the request is ineligible, the application leaves both accounts unchanged.

## Logic

- The accounts must be different and the transfer must be positive.
- Only the balance above the sender's reserve can be spent.
- Check the recipient's current balance against the limit before computing the remaining capacity. Only credit an amount that fits.
- Preserve both account identifiers and reserves. The amount debited must equal the amount credited.

## Acceptance criteria

- With 100.50 on the sending account and 100.49 reserved, transferring 0.01 to a recipient with 9.99 and a limit of 10.00 leaves balances of 100.49 and 10.00.
- Under the same starting conditions, requesting 0.02 changes neither balance.
- A recipient at the limit cannot receive even 0.01.

## Where to review this behavior

The [transfer contract](transfer.spec.axv) covers eligible inputs. The [application guard](../src/client.axv) handles ineligible requests before calling the transfer. The [LastCentFits example](scenarios.spec.axv) exercises the maximum representable two-decimal balance.

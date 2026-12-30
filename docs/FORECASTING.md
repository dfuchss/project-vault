# Recurring detection & cash-flow forecasting

How Project Vault detects recurring series and projects your balance forward — deterministic and
explainable, computed on-device in `crates/analytics` (`recurring` and `forecast`).

![Forecast card](screenshots/forecast.png)

## Recurring detection

`detect` groups transactions by a **merchant key** (first stable alphanumeric token of the
counterparty, uppercased), then splits each payer into **amount clusters** so a fixed salary isn't
merged with the same employer's bonuses. A cluster becomes a series when it has enough occurrences
(default 3) whose gaps form a regular **cadence** (monthly / quarterly / yearly) — and a *majority* of
the actual gaps must match that cadence, not just the median, so noisy "PAYPAL"/"VISA" groups don't
produce bogus series. **Transfers are excluded** (internal money movements are never a bill or income).

### Series change, and series end

A bill you pay for years is not one number. Two things happen to it, and both used to corrupt the
forecast:

**The amount changes.** Rent goes from 850 € to 910 €. Clustering is by *amount*, so a big enough rise
lands in two clusters — the old rent and the new one. Taking the median over everything would project a
rent nobody pays; leaving the clusters apart would project the old rent forever *and* hide the new one
until it has three occurrences of its own, so the rent would drop out of the forecast the month after it
went up. So `detect` **stitches clusters back together** when they cannot be two separate things: same
sign, **no overlap in time** (one ends before the other begins — a landlord charging rent *and* a
service charge every month overlaps, and stays split), and a handover no longer than three of the
earlier cluster's own gaps. Inside the stitched series the occurrences are then split **in time order**
into price levels (4 % or 2 € apart; a lone odd charge is an outlier, not a level), and the **newest
level** is the typical amount. The step is reported as an `AmountChange` — *850 € → 910 € since March* —
and shown on the recurring list, because a rent increase is worth seeing, not just worth absorbing.

**The series ends.** A subscription is cancelled, a contract runs out — and nothing announces it; the
transactions simply stop. A series is marked **inactive** when its next occurrence is more than
`cadence + 21 days` overdue: due one period after the last one, plus three weeks of grace for
billing-day drift (a bill "on the 1st" posting on the 3rd), weekend shifts and the odd skipped month.
That ends a monthly series about seven weeks after its last payment and a yearly one a year and three
weeks after — so a yearly insurance is never called dead at eleven months, when it simply isn't due yet.
An **income** also counts as paid when the same payer sends a *larger* amount on the due date: a
salary with a bonus on top falls outside the amount cluster, but the salary is in it.
The usual amount stays what it was.
Inactive series are **excluded from the forecast** and from the fixed-cost summary, and shown **dimmed**
in the recurring list as *ended · last seen March 2026* — so nothing a user was paying vanishes without
a word. They are kept there for **twice** the time it took to declare them dead (a floor of half a year,
so about six months for a monthly series and two years for a yearly one: how long a dead series is worth
looking at scales with how often it used to happen); past that the line is history and drops off. They are never deleted:
if the payment resumes, the series is live again by itself; the user can hide it for good, or add it by
hand (`recurringManual`) to keep projecting it.

The reference date for that judgement is **clamped to the newest transaction in the vault**. Statements
are imported by hand here — if the vault has not been fed for two months, every series would otherwise
look dead and the forecast would empty itself. Staleness is measured against how far the data reaches,
not against the wall clock.

**Hand-authored series are never aged out.** A manual series carries the user's own amount and next
date; the staleness rule is about detected history and does not overrule what the user declared.

Hiding a series is not a way of preserving it: a hidden series obeys the very same lifecycle, so once
it has ended and passed the point of being worth looking at, it leaves the hidden list too. It is
removed because it stopped happening, never because it was hidden — and the override stays in the
vault, so if the payments ever resume the series comes back, still hidden.

You can **rename** or **hide** a detected series, or **add your own** (selected from an existing
counterparty, so the amount comes from real data — never free text). Overrides and manual series are
stored in the vault (`recurringOverride` / `recurringManual`).

## The forecast

The forecast rolls **net worth** forward to six months after the current one. It rests on one
principle: every cash movement that is not a transfer belongs either to a **projected series** or to
the **irregular part**, and to exactly one of them.

### Where it starts

The balance is as old as the data, so the projection starts on the day of the **newest transaction**
(at most today), not today and not next month. The first point is the end of that month: what is still
to come in it. If the last import was three months ago, the months since are projected too.

### Fixed items

Every running series of the recurring list, detected or added by hand, is projected on its due dates.
A payment that is **due but not in the data yet** still comes: with data up to the 16th, a salary due on
the 15th is in the first month. This holds as long as the series counts as running (see above), and an
overdue payment is expected once. A hand-authored series starts on the date the user gave; once that has
passed, it continues one period after its last matching payment.

The card shows the fixed income and costs of an *average* month: a quarterly bill counts with a third
and a yearly one with a twelfth. The projection itself has the full amount in the month it is due, and
the table under the chart shows which month that is.

### The irregular part

Everything the series do not explain: groceries, fuel and one-off shopping, but also refunds, tax
returns and bonuses. Which payments are explained is decided on the history:

- A payment that matches a **projected series** by merchant key and amount (within the detector's
  tolerance) is fixed, also at an **earlier price level**: last year's rent was rent. A hand-authored
  series is matched the same way, by the merchant key of its name.
- A payment of a series that has **ended** is left out: it will not come back.
- A **hidden** running series is not projected, so its payments are irregular.
- An income that stands in for a missing regular one, but is larger, is a salary with a **bonus** on
  top: the usual amount is fixed, only the rest is irregular. If the salary came besides, the whole
  payment is a bonus.

Irregular income and spending are then averaged per month:

- Only **full months** count, at most the latest 12, and one without any movement counts as zero. A
  month is full if the data reaches from its first to its last day. The account with the highest
  turnover decides that: a credit card whose history goes back further does not show a whole month.
- **Recent months weigh more**: a month six months older counts half as much.
- **Extreme months are limited**: a monthly net further than three standard deviations from the median
  counts as if it were exactly that far away. The standard deviation is estimated as 1.4826 times the
  median absolute deviation, which a single extreme month cannot inflate. The excess is taken from the
  side that caused it, so the two averages still add up to the net.

These are common default values, not fitted to anyone's data. The first, partial month gets the share of
the average that belongs to its remaining days.

**Expected balance** = balance before + fixed income - fixed costs + irregular income - irregular
spending. The *typical change* on the card is that sum for an average month.

### The range

The band around the line is an **80 % range**: if the coming months are like the past ones, the balance
ends up inside in 8 of 10 cases. Two things make it uncertain:

- The months differ. With a standard deviation `s` of the monthly net, `k` independent months add up to
  a variance of `k·s²`.
- The average itself is an estimate from few months, and if it is off, it is off in the same direction
  every month. That adds `k²·s²/n`, where `n` is the number of months, less than counted because of the
  weights (12 months are worth about 10).

The half-width is `t·√(k·s² + k²·s²/n)`, with `t` the 90 % quantile of Student's t distribution (`n - 1`
degrees of freedom): 1.38 for ten months, more for fewer. `s` is computed **before** extreme months are
limited: one unusual month should not shift the line much, but the range has to allow for another one.

If the lower edge crosses zero, the card warns of a **possible cash shortfall**.

With fewer than **three full months** there is no range, and the card says so. Without any full month
only the series are projected.

## Limitations

- The range covers the irregular part only. A cancelled contract, a new job or a rent increase is not in
  it until the data shows it.
- The irregular average assumes that the coming months are like the past ones. Seasons are not modelled:
  a yearly tax refund or the December shopping is spread over all months.
- A large one-off income is still partly expected to repeat, more so with few months of data.
- A hand-authored series with a name that has nothing to do with its counterparty matches no payments,
  so these count twice: as projected and as irregular spending.
- Staleness is judged against the vault as a whole. If one account is imported up to date and another is
  months behind, series on the neglected account can be called ended early; they come back on the next
  import. Spending missing on an account other than the main one counts as zero.

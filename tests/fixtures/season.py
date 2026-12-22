"""Fictional Lake Street Film Society pilot. Dollar amounts in the ledger are integer cents."""
import argparse
import json
import random


def close_offer(events, deadline, price, variable_cost, fixed_quotes):
    """One revocable conditional pledge per member, free to lapse before collection."""
    active = set()
    for day, member, confirms in sorted(events, key=lambda e: e[0]):
        if day <= deadline:
            if confirms:
                active.add(member)
            else:
                active.discard(member)
    fixed = sum(fixed_quotes.values())
    margin = price - variable_cost
    if margin <= 0:
        raise ValueError("offer cannot cover fixed quotes")
    threshold = (fixed + margin - 1) // margin
    committed = len(active)
    funded = committed >= threshold
    return dict(confirmed=committed, threshold=threshold, collected=price * committed if funded else 0,
                margin_after_costs=committed * margin - fixed if funded else 0,
                lapsed=0 if funded else committed)


def fallback_trial(seed):
    rng = random.Random(seed)
    # Pair comparable titles and give one in each pair the paid fallback.
    # Generate potential outcomes before choosing treatment, keeping volunteers in both groups.
    allocation = random.Random(seed + 1)
    groups = {g: dict(attempts=0, on_time=0, volunteer_on_time=0, paid_gb=0, escalations=0)
              for g in ("volunteer", "with_fallback")}
    for pair in range(50):
        treated = allocation.randrange(2)
        for title in range(2):
            paid = title == treated
            group = groups["with_fallback" if paid else "volunteer"]
            for _ in range(10):
                volunteer = rng.random() < (0.7 if pair % 2 else 0.9)
                reachable = rng.random() < 0.95
                before_deadline = rng.random() < 0.95
                group["attempts"] += 1
                group["volunteer_on_time"] += volunteer
                group["on_time"] += volunteer
                if paid and not volunteer:
                    group["escalations"] += 1
                    if reachable:
                        group["paid_gb"] += 2
                        group["on_time"] += before_deadline
    paid = groups["with_fallback"]
    # Two full copies of each treated 2 GB title for one month, at one cent/GB-month.
    retention = 2 * 2 * 50
    # One hour setup plus one minute per escalation, at $24/hour.
    labor = 2400 + 40 * paid["escalations"]
    additional = paid["on_time"] - groups["volunteer"]["on_time"]
    cost = retention + paid["paid_gb"] + labor
    return dict(seed=seed, groups=groups, retention_cents=retention, delivery_cents=paid["paid_gb"],
                labor_minutes=60+paid["escalations"], labor_cents=labor,
                incremental_cost_cents=cost, estimated_extra_on_time=additional,
                cost_cents_per_extra_on_time=round(cost/additional, 2) if additional > 0 else None)


def experiment(seed):
    quotes = {"rights_for_three_programs": 180000, "curator": 90000, "support": 30000}
    def season(count):
        # One duplicate, one timely withdrawal and a late replacement.
        events = [(10, member, True) for member in range(count + 1)]
        events += [(11, 0, True), (14, count, False), (16, count + 1, True)]
        return close_offer(events, 15, 1500, 300, quotes)
    return dict(fictional=True, quotes_cents=quotes, season_price_cents=1500,
                variable_cents_per_member=300, funded=season(254), near_miss=season(249),
                fallback_trial=fallback_trial(seed))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=int, default=2718)
    print(json.dumps(experiment(parser.parse_args().seed), indent=2))

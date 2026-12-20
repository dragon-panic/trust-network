Feature: A workshop can change carriers within a shared delegation

  Scenario: The last five cents survive a lost receipt and a race
    Given two workshop buyers with one twenty cent transit delegation
    When one settles three decimal GB at five cents per GB and restarts
    Then only one buyer can reserve five hundred MB at ten cents per GB
    And a missing final reading blocks reuse until the original receipt settles once

  Scenario: Only accepted downstream payload consumes the allocation
    Given two workshop buyers with one twenty cent transit delegation
    When the relay installs a two-way route for a five byte allocation
    Then substituted sessions, repeated frames, stale leases and oversized charges are refused
    And a restart keeps the remaining quota and withdrawal closes the current route

  Scenario: A new carrier session needs a fresh binding
    Given two workshop buyers with one twenty cent transit delegation
    When the relay installs a two-way route for a five byte allocation
    Then a replacement path inherits the used bytes and rejects the old generation

  Scenario: Disconnected purchases have to fit separate prior holds
    Given two workshop buyers with one twenty cent transit delegation
    When one settles three decimal GB at five cents per GB and restarts
    Then the two buyers can each use half of the final GB under separate commitments

  Scenario: Withdrawal can arrive before its receipt
    Given two workshop buyers with one twenty cent transit delegation
    When the relay installs a two-way route for a five byte allocation
    Then a lost withdrawal receipt keeps the hold while forwarding has already stopped

  Scenario: Subscription cancellation is independent of carriage
    Given two workshop buyers with one twenty cent transit delegation
    When one settles three decimal GB at five cents per GB and restarts
    Then withdrawing the association feed leaves the grower subscription and last bill intact

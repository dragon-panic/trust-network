@cqrs
Feature: A provider can answer again from its committed domain events

  Scenario: A partially written event and a lost reply survive restart
    Given the runner accepted an order and the custodian reserved its fee
    When the two providers restart with unfinished event files on disk
    Then retries recover the original acceptance and reservation
    And querying the balances and job count appends no events

  Scenario: A damaged history fails within its own authority
    Given the runner accepted an order and the custodian reserved its fee
    When an earlier event disappears from the runner's stream
    Then rebuilding the runner detects a revision gap
    And the payment provider can still account for the reserved fee

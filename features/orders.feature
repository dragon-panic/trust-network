@function
Feature: A bounded function order survives its first editor and its first reply

  Scenario: Lost acceptance can be recovered by a stable client reference
    Given Mira permits Jo to order a bounded inspection of cut 7
    When Jo submits the same accepted terms again after losing the reply
    Then both submissions identify one recorded job
    And the provider's acceptance identifies the original offer and grant

  Scenario: Reusing a reference with different terms is a conflict
    Given Jo has ordered an inspection of cut 7
    When Jo submits different terms under the same reference
    Then the function provider preserves the first order and reports a conflict

  Scenario: Revocation has a local cutoff
    Given Jo has ordered an inspection of cut 7
    When Mira revokes Jo's authority and Jo tries to order again
    Then the new order is denied
    And the first acceptance still establishes Jo's authority at the recorded entry

  Scenario: A signer cannot establish historical authority with a date alone
    Given Mira permits Jo to order a bounded inspection of cut 7
    When a reviewer receives only Jo's signed acceptance
    Then historical authorization is undetermined

  Scenario: Pickup has its own authority and expiry
    Given a completed inspection under the saved order reference
    When an observer presents the reference on an authenticated circuit
    Then the observer cannot collect the result

  Scenario: The result refers to the booked edition
    Given a completed inspection under the saved order reference
    When Mira publishes cut 8 and the named reader collects Friday's result
    Then the inspection still identifies cut 7
    And attaching it at the obsolete revision leaves cut 8 current

  Scenario: A standing instruction has a collection and a finite budget
    Given Mira funds a standing inspection instruction for one collection
    When a delegate orders eligible jobs until the budget is committed
    Then the next job is declined
    And an order for a different collection cannot use the instruction

  Scenario: An identity function acts when the production publishes a matching edition
    Given Mira funds a standing inspection instruction for one collection
    When the identity function receives the signed release and its matching offer twice
    Then both notifications resolve to one authorized inspection
    And a release for different bytes cannot trigger that offer

  Scenario: Even the named reader has a pickup deadline
    Given a completed inspection under the saved order reference
    When the named reader collects after the pickup period
    Then the expired pickup is refused

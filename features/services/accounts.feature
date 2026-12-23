@clearing @payment
Feature: Earned fees and posted funds have different custodians

  Background:
    Given an inspection offer at two credits per eligible KiB up to sixty KiB
    And the production reserves 120 credits with its chosen payment provider

  Scenario: Eligible work and matching pickup earn one fee
    When the runner reports 45 eligible KiB and the named reader acknowledges that output
    Then the clearinghouse signs a calculation for 90 credits
    And the payment account still shows a reservation for 120 credits

  Scenario: Redelivery cannot post an obligation twice
    When the same earned 90 credit instruction reaches the custodian twice
    Then the provider returns the same signed execution receipt twice
    And the runner receives 90 credits and the production recovers 30

  Scenario: A provider cannot pay against somebody else's evidence
    When the reader's signed acknowledgment identifies a different output
    Then the clearinghouse cannot issue a posting instruction
    And the payment account still shows a reservation for 120 credits

  Scenario: Compatible software cannot substitute a different clearer
    When a different clearinghouse signs a correctly shaped payment instruction
    Then the custodian refuses the instruction
    And the payment account still shows a reservation for 120 credits

  Scenario: A reservation has one custodian
    When a replacement payment service receives the original instruction
    Then the replacement cannot spend the original reservation

  Scenario: Reserving the last credits is one local decision
    When two requests compete for the last available credits
    Then only one competing reservation is funded

  Scenario: A held obligation requires its agreed disposition
    When the custodian records a dispute hold before the instruction arrives
    Then the held credits stay reserved until the named arbitrator acts

  Scenario: Delayed requests cannot reopen a resolved dispute
    When the custodian records a dispute hold before the instruction arrives
    And the clearer joins the dispute and the arbitrator allows posting
    Then after restart both requests recover the dispute without blocking payment

  Scenario: A later reviewer can work with the operator offline
    When the reader keeps the settled evidence bundle and the providers go offline
    Then the retained offer, acceptance, result, acknowledgment, calculation and execution receipt cross-check
    And changing the reported amount invalidates the bundle

  Scenario Outline: Even the selected clearer has limited authority
    When the recognized clearer changes the <field> on the posting instruction
    Then the custodian rejects the changed funding terms
    And the payment account still shows a reservation for 120 credits

    Examples:
      | field  |
      | unit   |
      | payee  |
      | amount |

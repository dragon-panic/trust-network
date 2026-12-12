Feature: Applications exchange selected items and optional extensions

  Scenario: An auditor needs only the inventory and audit authority
    Given the same signed inventory is available from a file and Mira's IDS
    And the auditor has an audit allowance and no private ticket
    When Mira lists actions for the inventory
    Then no allowance has been spent
    When she runs the audit with each source
    Then both reports identify the same inventory
    And only the audit allowance has decreased

  Scenario: A new photo revision keeps the rating and leaves the old recipe behind
    Given Jo rated the photo address and Mira developed its first revision
    When Mira publishes a second revision
    Then a basic viewer can display it without extensions
    And an authorized editor finds Jo's rating and starts without the old recipe

  Scenario: An editor cannot silently discard an unfamiliar inline field
    Given a photo has a signed inline extension the editor cannot preserve
    When the editor tries to save a crop in the base record
    Then it declines the edit and the signed record stays unchanged

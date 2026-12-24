Feature: The service decides which signed permissions it honors

  Scenario Outline: A publishing circuit stays limited when Jo gains and loses grants
    Given the collection advertises direct and routed access to the same provider
    When Mira separates publishing from viewing over <access>
    Then Jo's new reading grant cannot widen the publishing circuit
    And withdrawing the editor grant stops retries and polls while the reader stays connected

    Examples:
      | access |
      | FIFO   |
      | routed |

  Scenario: Delayed access decisions cannot undo Mira's later choice
    Given Mira confirms the default collection access and loses the reply
    When Mira requires reading grants and the collection reopens
    Then concurrent retries recover her first decision and Jo still needs a grant
    And after Mira opens reading again a retry cannot close it

  Scenario: Replaying an old edition and its inspection leaves the new edition in place
    Given a completed inspection under the saved order reference
    When Mira attaches the inspection to the first edition and publishes a second
    Then after restart the first edition and inspection each have one entry despite retries

  Scenario: An editor loses publication and subscription but keeps a separate reading grant
    Given Mira requires grants on her collection and gives Jo an editor role and a separate reading grant
    When Jo publishes Mira's signed edition and follows the release on an open circuit
    And Mira files the signed withdrawal in her IDS and Jo still receives the release
    And Mira revokes the editor grant while Jo stays connected
    Then Jo cannot publish or receive further releases on that circuit
    And Jo can still query the edition after the collection reopens
    And replaying the old grant fails while a fresh issuance works

  Scenario: A grant cannot override collection ownership or publication rules
    Given Mira requires grants on her collection and gives Jo an editor role and a separate reading grant
    Then the collection refuses grants for another collection, expired grants and delegated administration
    And Jo cannot revoke Mira's grant or publish a substitution signed only by Jo
    And a different connected actor cannot use Jo's permissions

  Scenario: Editors lose publishing on removal while a personal reading grant survives
    Given the collection advertises direct and routed access to the same provider
    And the workshop gives Editors a roster at another provider and admits Jo
    When Mira separates publishing from viewing over FIFO
    Then Jo's new reading grant cannot widen the publishing circuit
    And Jo can check his seat without seeing the roster
    When the roster goes offline Jo can still read but cannot publish or poll
    And Mira removes Jo while his publishing circuit stays open
    Then replaying his signed admission leaves Jo outside Editors and able to read
    When a replacement administrator readmits Jo to Editors
    Then withdrawing the editor grant stops retries and polls while the reader stays connected

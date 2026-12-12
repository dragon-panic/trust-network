Feature: The service decides which signed permissions it honors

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

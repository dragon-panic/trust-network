Feature: Inspect a save without disclosing the letter to a manager

  Scenario: A read and a submission belong to one edit
    Given Mira has Friday and Saturday notes in one catalogued collection
    When Mira saves a revised Friday note through an observed collection client
    Then inspection shows the reader, signer, schema and two measured exchanges
    And the provider holds the inspected revision and the activity report omits the letter

  Scenario: The compact inspector works without installed applications
    When Jo opens the inspector from a recording selection with no manager installed
    Then inspecting permissions keeps the recording selected without opening it

  Scenario: A handoff pause applies to the calling application
    When Jo opens Permissions without selecting an application
    Then Jo cannot arm a handoff pause for every application at once
    And with Resources and Notes installed Jo can stop the handoff before the editor starts
    And continuing the handoff still leaves reading the Friday note subject to approval

  Scenario: An installed desktop keeps the position of the first retired shortcut
    Then a saved sidebar keeps its other pins and replaces retired tools once across restarts

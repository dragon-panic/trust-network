Feature: Access to other networks uses independently verified attachments

  Scenario: A signed endpoint still needs a locally supported connection method
    Given independent operators for a directory and two storage services
    When an owner publishes a signed route with an unavailable method
    Then both bootstrap and service routes reject unsupported methods and disallowed IPC paths
    And an unavailable local pipe is distinct from a live operator refusal

  Scenario: Public invitations carry one pin and no participant inventory
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she publishes one home invitation as a file, link and QR code
    Then the three invitations attach empty clients without enrollment
    And a conflicting pin or unavailable endpoint cannot displace an attachment

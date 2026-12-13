Feature: Access to other networks uses independently verified attachments

  Scenario: A signed endpoint still needs a locally supported connection method
    Given independent operators for a directory and two storage services
    When an owner publishes a signed route with an unavailable method
    Then both bootstrap and service routes reject unsupported methods and disallowed IPC paths
    And an unavailable local pipe is distinct from a live operator refusal

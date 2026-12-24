Feature: Access to other networks uses independently verified attachments

  Scenario: A signed endpoint still needs a locally supported connection method
    Given independent operators for a directory and two storage services
    When an owner publishes a signed route with an unavailable method
    Then both bootstrap and service routes reject unsupported methods and disallowed IPC paths
    And an unavailable local pipe is distinct from a live operator refusal

  Scenario: A routed attachment cannot turn an advertisement into a local path
    Given independent operators for a directory and two storage services
    Then local and routed clients choose different methods from one signed registration
    And replacing the next hop preserves the signed collection placement

  Scenario: Public invitations carry one pin and no participant inventory
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she publishes one home invitation as a file, link and QR code
    Then the three invitations attach empty clients without enrollment
    And a conflicting pin or unavailable endpoint cannot displace an attachment
    And the reader keeps the installed pin until explicitly replacing it under the same name

  Scenario: An interrupted invitation recovers one approved offer
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    Then after losing the offer reply she recovers its original expiry after restart

  Scenario: The operator can approve one credential for an offer
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And two new participants race to redeem the same one-use enrollment offer
    Then one gets the same signed decision after restart and neither receives service access
    And an expired or withdrawn offer cannot enroll another participant

  Scenario: A grant for one note ends at the next request
    Mira grants Friday to the winner of a one-use enrollment offer.
    The reader still needs two circuit permissions and a private lookup.
    Once Friday verifies, Monday and the collection list stay private.
    Withdrawal must stop the next read while Mira keeps her copy.
    The reader reconnects after restart and verifies a separate range.
    Then two installations verify Friday and enforce withdrawal on the same FIFO circuit

  Scenario: The signed note survives a verified change of provider
    Given Mira initializes home without an external operator
    When she starts the node before unlocking the agent and enrolls personal
    And she creates notes and signs the Friday note
    And she moves the note after checking a frozen writer and a substituted provider
    Then the independent IDS can restart without changing the note or its original signature

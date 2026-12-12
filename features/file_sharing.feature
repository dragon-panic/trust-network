@application
Feature: Sharing a real file composes autonomous providers

  Scenario: Publish today and collect in another process
    Given a fresh file-sharing network and a binary file of 45 KiB
    When Mira publishes it for the named reader
    And the reader fetches the share after both clients restart
    Then the destination file matches its source byte for byte
    And the retained evidence accounts for a single 90 credit fee
    And replaying the streams reconstructs the same balances and transfer counts

  Scenario: Giving another participant the share cannot spend a delivery grant
    Given a fresh file-sharing network and a binary file of 45 KiB
    When Mira publishes it for the named reader
    And an uninvited observer tries to fetch the same share
    Then no destination file is written and no fee is posted

  Scenario: A retry after a posted fee preserves the posting
    Given a fresh file-sharing network and a binary file of 45 KiB
    When Mira publishes it for the named reader
    And the reader repeats a successful pickup after losing the posting reply
    Then the destination file matches its source byte for byte
    And the retained evidence accounts for a single 90 credit fee

  Scenario: A recipient runs a client without the provider's private wallets
    Given a fresh file-sharing network and a binary file of 45 KiB
    When Mira publishes it for the named reader
    And a separate workstation collects through the provider's stream access point
    Then the destination file matches its source byte for byte
    And the retained evidence accounts for a single 90 credit fee

  Scenario: An empty file is a valid edition
    Given a fresh file-sharing network and an empty file
    When Mira publishes it for the named reader
    And the reader fetches the share after both clients restart
    Then the destination file matches its source byte for byte
    And zero eligible KiB releases the full reservation

  Scenario: The publisher can recover a completed share by its saved ticket path
    Given a fresh file-sharing network and a binary file of 45 KiB
    When Mira publishes it for the named reader
    And the publisher retries the same share before trying a different source at that path
    Then the original ticket and its single reservation survive the conflict

  Scenario: The publisher resumes an upload after a provider stops midway
    Given a fresh file-sharing network and a binary file of 45 KiB
    When the worker loses its archive circuit and Mira attempts publication
    Then the job and reservation exist but no ticket has been issued
    When the circuit is restored and Mira retries the saved publication
    And the reader fetches the share after both clients restart
    Then the destination file matches its source byte for byte
    And the retained evidence accounts for a single 90 credit fee

  Scenario: Testing the host does not pay the runner for a pickup
    Given a fresh file-sharing network and a binary file of 45 KiB
    When Mira publishes it for the named reader
    And Mira audits one block of her retained inventory
    Then the audit consumed bandwidth with the full reservation still open

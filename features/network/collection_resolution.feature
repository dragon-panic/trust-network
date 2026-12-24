Feature: Two calendars can share a schema and use different providers

  Scenario: A schema alone leaves the destination ambiguous
    Given Mira's household and studio calendars accept events with no default calendar
    When she saves an event without choosing a calendar
    Then the client requests a destination before sending either provider the event
    When she selects the studio calendar
    Then only the studio receives the write

  Scenario: A foreign claim cannot redirect a write around a studio outage
    Given a peer claims a different assignment while the studio provider is offline
    When Mira queries both calendars
    Then the client returns household events and marks the studio results incomplete
    And the household subscription continues from its own cursor
    When Mira attempts to save a studio event
    Then neither provider receives the failed write and only the local assignment works on restart

  Scenario: Rotation reaches both calendars after an outage
    Given both calendar providers are offline
    When the IRS rotates Mira's key and both providers return
    Then both reject new events signed with her former key
    And both assignment revisions remain unchanged

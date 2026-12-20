Feature: A service can operate without an IDS account

  Scenario: Profiles move and retire independently
    Given independent operators for a directory and two storage services
    When both IDS operators stop and a calculator enrolls without placement
    Then two profiles under one key answer distinct queries over FIFO and fragmented memory streams
    And one moves and withdraws while the other survives an IRS restart
    And a replacement key must register its own routes

  Scenario: Service publication cannot authorize a caller
    Given independent operators for a directory and two storage services
    When both IDS operators stop and a calculator enrolls without placement
    Then admission, profile, key and replay checks stop mismatched introductions

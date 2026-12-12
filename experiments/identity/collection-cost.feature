Feature: Cost of separate collection providers

  Scenario: Follow the same two collections and replace one player and one provider
    Given five paired installations with one and two active storage providers
    When the clients edit and follow both sources, replace a player and move the watchlist
    Then the measured calls, bytes, journal growth and latency cover every operation

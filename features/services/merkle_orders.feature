Feature: Seed terms and grouped deliveries have independent prices
  Scenario: The first range stops and the final posting reply is lost
    Given independent operators for a directory and two storage services
    Then a seed, a resumed range and a whole archive earn exactly their three agreed prices

  Scenario: A publishing operator buys retention at a separate home
    Given independent operators for a directory and two storage services
    Then the IDS pays once for an accepted edition and refuses a changed seed order

Feature: The tracker carries one offer for a verified public manifest
  Scenario Outline: A cold buyer crosses two overloaded trackers and the <tier> returns first
    Given independent operators for a directory and two storage services
    Then Z finds a signed Merkle edition from X alone after a gap and the <tier> returns first

    Examples:
      | tier     |
      | primary  |
      | fallback |

Feature: The owner signs the data independently of its storage
  Scenario: Read streams without a block market
    Given independent operators for a directory and two storage services
    Then empty, inline and multi-frame items verify and incomplete reads stay provisional

  Scenario: The same encrypted revision survives repacking and relocation
    Given independent operators for a directory and two storage services
    Then the same authorized item verifies through two layouts and detects a substituted recording
    And the collection moves with Archive offline and a new reader permission restores delivery

  Scenario: A personal operator adds optional services
    Given Mira initializes home without an external operator
    Then one local start runs an independent Archive and record Directory and reuses a deposit after restart

  Scenario: A signed Merkle edition remains seekable with its first page missing
    Given independent operators for a directory and two storage services
    Then an outside reader verifies block 3500 with three objects and the whole edition after repair

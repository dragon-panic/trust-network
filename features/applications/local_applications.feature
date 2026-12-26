Feature: One-use approvals on a local desktop with no packages or network

  Scenario: Jo can return to the same selection
    When Jo selects the second recording row, redraws, approves a preview and returns
    Then the desktop keeps the recording selected and opens only one preview

  Scenario: A refusal cannot turn into permission later
    When Jo declines a preview, answers again and selects the recording afresh
    Then only the new request and approval open a preview

  Scenario: Old decisions cannot follow a context change
    When Jo changes persona from a recording approval and tries the old answer
    Then the other persona starts without a selection and needs a fresh approval

  Scenario: Changing a worker budget cannot approve a preview
    When Jo opens Desktop budget during a preview, chooses Economical and restores Automatic
    Then the old answer opens nothing and the same recording still needs approval

  Scenario: A participant can open System Manager with no guest workers
    When Jo opens service usage and network connection separately from the host controls
    Then the desktop reports no workers or network and reveals no private work

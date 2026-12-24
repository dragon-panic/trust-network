Feature: The workshop controls participation and each speaker keeps their stream

  Scenario: The class reads a withdrawn photograph's discussion across two providers
    Given Thursday Class can read and contribute to a private water channel
    When Mira retries a photographed post after losing its acceptance and Jo replies
    Then Lee sees the reply before its parent and both readers agree after refresh
    When a moderator hides the picture and Mira withdraws the original
    Then Lee catches up without fetching the picture and Jo keeps his saved copy
    And neither an old pin nor an interrupted range read can retrieve the original

  Scenario: Membership, rotation and moderation are independent
    Given Thursday Class can read and contribute to a private water channel
    When the workshop freezes publication and removes Jo before rotating both secrets
    Then Jo loses both secrets and an old queued post needs fresh terms
    And a replacement instructor moderates the same channel until retirement

  Scenario: A late reader recovers signed history after the author moves and goes offline
    Given Thursday Class can read and contribute to a private water channel
    When Lee stops at 45 and Jo reads through the reply to photograph 47
    Then the withdrawal at 49 reaches Jo without another post
    When Mira posts 50 and moves her stream with only the live attachment
    Then a replacement reader recovers the thread and distinguishes withdrawal from outage

  Scenario: The workshop opts in to local group paths for readers
    Given Thursday Class can read and contribute to a private water channel
    When Visiting Students give Lee a second path into Thursday Class
    Then Lee keeps only reading through the second path after losing his direct seat
    And removing Lee from Visiting Students leaves a cycle with no seat

  Scenario: The operator sets up one group and each desktop chooses its sources
    Given Mira initializes home without an external operator
    When Mira creates the workshop channel and follows it again after removing her shortcut
    Then Jo can repair a lost announcement without resending the photograph

  Scenario: A new reader gets future issues and a returning reader has a gap
    Given Thursday Class can read and contribute to a private water channel
    When Mira opens a second channel with continuous individual admissions
    Then Lee cannot unlock the earlier issue and Jo cannot unlock his missing week

  Scenario: Workshop suspension overrides surviving permissions
    Given Thursday Class can read and contribute to a private water channel
    When Jo opens the class, a second group and a separately granted notebook
    Then suspension stops all three paths and reinstatement restores only surviving rights

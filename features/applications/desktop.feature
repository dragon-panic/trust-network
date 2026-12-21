Feature: The participant can recover a desktop without trusting Home

  Scenario: A failed Home cannot keep Jo out of the host menu
    When Jo stops a failed Home and chooses Shortcuts in the simulated desktop
    Then Jo can deny the overview, open Resources and exit from host settings

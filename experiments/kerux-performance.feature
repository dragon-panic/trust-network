Feature: Two independent viewers use a delayed archive on a ten-minute programme

  Scenario: Measure continuous playback and concurrent seeks on separate allowances
    Given a paced Kerux screening run with an 80 millisecond added round trip
    Then the full ten minutes decode and every concurrent seek yields the selected ten seconds
    And the two signed archive balances account for the measured ciphertext separately
    And startup, stalls, and the same manifest decision at different history lengths are recorded

Feature: Archive behavior at renewal and block boundaries

  Scenario: A host returns while its old index and coverage records are still live
    Then old and partially renewed tracker leases cannot signal recovery

  Scenario: A range ends at the last byte of a two-block share
    Given a file extending five bytes into its second large CAS block
    When a separate client reads the private share and then seeks across one data block boundary
    Then the full stream matches its source and the seek fetches two data blocks

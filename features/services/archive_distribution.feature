Feature: Readers of an ordinary signed recording distribute ciphertext
  Scenario: Simultaneous customers use an Archive with no preset upstream
    Given independent operators for a directory and two storage services
    Then simultaneous cold readers share one discovered fill per recording block

Feature: Applications and recordings share the same Archive path

  Scenario: Readers recover signed revisions and a visitor follows two public applications to the same library
    Given independent operators for a directory and two storage services
    Then after the origin leaves a reader recovers all four resources and a visitor can follow both applications to the library but cannot read the recording

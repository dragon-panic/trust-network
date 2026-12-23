Feature: A recommendation grants no access or authority
  Scenario: Two curators and one syndicated review
    Then Jo compares a pinned review with a stable recommendation and follows Mira without either curator

  Scenario: Lee can distinguish the reviewed Notes release from the current listing
    Then Lee sees which Notes revision the photographer reviewed even after the stable link changes

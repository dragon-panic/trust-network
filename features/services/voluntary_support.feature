Feature: Voluntary contributions use a separate payment mandate
  Scenario: A retry and two cancelled months leave just one payment
    Then a monthly contribution posts once and cancellation stops future payments

Feature: Orders
  What the till does with an order until it is paid.

  Background:
    Given an empty order

  Scenario: Several drinks in the same order
    When the customer asks for these drinks:
      | drink    | quantity |
      | Latte    | 1        |
      | Tea      | 2        |
      | Espresso | 1        |
    Then the order has 3 lines
    And the total is "8.30"

  Scenario: Nothing is paid without a customer
    When the customer asks for 1 of "Tea"
    And the order is paid
    Then the shop says "Who is it for?"

  Scenario: An empty order is not paid
    When the order is paid
    Then the shop says "There is nothing to pay"

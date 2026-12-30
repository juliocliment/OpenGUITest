// What the steps of Loyalty.feature do.

var shop = Aliases.CoffeeShop.MainForm;

Given("an empty order", function () {
  shop.StripMainMenu.Click("Order|New");
});

When("the customer asks for {arg} of {arg}", function (quantity, drink) {
  shop.drink.ClickItem(drink);
  shop.quantity.wValue = quantity;
  shop.add.ClickButton();
});

When("the customer shows the loyalty card", function () {
  shop.member.wState = cbChecked;
});

When("the order is paid", function () {
  shop.pay.ClickButton();
});

Then("the total is {arg}", function (total) {
  aqObject.CheckProperty(shop.total, "Text", cmpEqual, "Total: " + total);
});

Then("the shop says {arg}", function (text) {
  aqObject.CheckProperty(shop.status, "Text", cmpEqual, text);
});

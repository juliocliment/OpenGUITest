// What the steps of the scenarios do.

var shop = Aliases.CoffeeShop.MainForm;

function add(drink, quantity) {
  shop.drink.ClickItem(drink);
  shop.quantity.wValue = quantity;
  shop.add.ClickButton();
}

Given("an empty order", function () {
  shop.StripMainMenu.Click("Order|New");
});

When("the customer asks for {arg} of {arg}", function (quantity, drink) {
  add(drink, quantity);
});

// With a table: its first row has the names of the columns.
When("the customer asks for these drinks:", function (drinks) {
  for (let i = 1; i < drinks.RowCount; i++) {
    add(drinks.Value(i, 0), aqConvert.StrToInt(drinks.Value(i, 1)));
  }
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

Then("the order has {arg} lines", function (lines) {
  aqObject.CheckProperty(shop.order, "wRowCount", cmpEqual, lines);
});

Then("the shop says {arg}", function (text) {
  aqObject.CheckProperty(shop.status, "Text", cmpEqual, text);
});

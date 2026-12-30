# Adds up the sales of a day, that are in a CSV file, and writes them in two ways. No program is opened.
import csv
import os
import tempfile
from collections import defaultdict
from decimal import Decimal


def read_sales():
    with open(os.path.join(str(Project.Path), "Data", "sales.csv"), newline="", encoding="utf-8") as file:
        return list(csv.DictReader(file))


def by(column, sales):
    """The totals of each customer, or of each drink."""
    totals = defaultdict(list)
    for sale in sales:
        totals[sale[column]].append(Decimal(sale["Total"]))
    return dict(sorted(totals.items()))


def discount(amount, percent):
    return f"{Decimal(amount) * Decimal(percent) / 100:.2f}"


def write_report():
    """Leaves report.txt and totals.xml in the temporary folder, and says which one it is."""
    folder = os.path.join(tempfile.gettempdir(), "CoffeeShop")
    os.makedirs(folder, exist_ok=True)
    sales = read_sales()
    customers = by("Customer", sales)
    with open(os.path.join(folder, "report.txt"), "w", newline="\r\n", encoding="utf-8") as file:
        for name, totals in customers.items():
            file.write(f"{name}: {len(totals)} {'sale' if len(totals) == 1 else 'sales'}, {sum(totals)}\n")
        file.write(f"All: {sum(sum(t) for t in customers.values())}\n")
    with open(os.path.join(folder, "totals.xml"), "w", newline="\r\n", encoding="utf-8") as file:
        file.write('<?xml version="1.0" encoding="UTF-8"?>\n')
        file.write(f'<totals sales="{len(sales)}">\n')
        for name, totals in customers.items():
            file.write(f'  <customer name="{name}">{sum(totals)}</customer>\n')
        file.write("</totals>\n")
    return folder


# In the plan by itself.
def FavouriteDrink():
    drinks = by("Drink", read_sales())
    favourite = max(drinks, key=lambda drink: sum(drinks[drink]))
    for drink, totals in drinks.items():
        Log.Message(f"{drink}: {sum(totals)}")
    aqObject.CompareProperty(favourite, cmpEqual, "Latte")

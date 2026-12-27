# Sales report: Python data, TURCH aggregation, a shared reference update.
sales = [
    {"region": "EU", "amount": 120},
    {"region": "US", "amount": 80},
    {"region": "EU", "amount": 40},
]

totals = [0, 0]
totals_ref = turch_ref(totals)

# @turch
for sale in sales {
    if sale.region == "EU" {
        totals_ref[0] = totals_ref[0] + sale.amount
    } else {
        totals_ref[1] = totals_ref[1] + sale.amount
    }
}
# @endturch

print("EU:", totals[0], "US:", totals[1])
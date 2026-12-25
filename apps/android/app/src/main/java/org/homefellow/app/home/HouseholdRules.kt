// Generated from assets/lists/household.json and assets/lists/appliance-care.json by scripts/contracts/household.py --write.
package org.homefellow.app.home

internal object HouseholdRules {
    enum class Source { People, Residents, Animals, Vehicles, Motor, Appliances }
    class Targets(val sources: List<Source>, val whole: Boolean)
    class Job(
        val group: String, val area: String, val target: String,
        val wide: Boolean, val field: String?, val related: List<String>,
    )
    val targets = mapOf(
        "people" to Targets(listOf(Source.People), true),
        "pets" to Targets(listOf(Source.Animals), false),
        "vehicles" to Targets(listOf(Source.Vehicles), true),
        "motor" to Targets(listOf(Source.Motor), false),
        "house" to Targets(listOf(Source.Appliances, Source.Residents, Source.Animals), true),
        "policy" to Targets(listOf(Source.Residents, Source.Animals, Source.Vehicles), true),
        "household" to Targets(listOf(), true),
        "default" to Targets(listOf(Source.Residents, Source.Animals), true),
    )
    val coverage = mapOf(
        "health_insurance" to "people",
        "car_insurance" to "motor",
        "home_insurance" to "household",
        "renters_insurance" to "household",
        "dental_insurance" to "people",
        "vision_insurance" to "people",
        "pet_insurance" to "pets",
        "life_insurance" to "people",
    )
    val jobs = mapOf(
        "vet" to Job("family", "pets", "pets", false, null, listOf("groomer")),
        "doctor" to Job("family", "care", "people", false, "medical_specialty", listOf()),
        "dentist" to Job("family", "care", "people", false, "dental_specialty", listOf()),
        "school" to Job("family", "care", "people", false, null, listOf()),
        "childcare" to Job("family", "care", "people", false, null, listOf()),
        "groomer" to Job("family", "pets", "pets", false, null, listOf("vet")),
        "plumber" to Job("house", "services", "house", true, null, listOf()),
        "electrician" to Job("house", "services", "house", true, null, listOf()),
        "handyman" to Job("house", "services", "house", true, null, listOf()),
        "heating_and_cooling" to Job("house", "services", "house", true, null, listOf()),
        "mechanic" to Job("house", "vehicles", "vehicles", false, null, listOf()),
        "cleaning" to Job("house", "services", "default", true, null, listOf()),
        "landscaping" to Job("house", "services", "default", true, null, listOf()),
        "internet" to Job("bills", "bills", "default", true, null, listOf()),
        "electricity" to Job("bills", "bills", "default", true, null, listOf()),
        "gas" to Job("bills", "bills", "default", true, null, listOf()),
        "water" to Job("bills", "bills", "default", true, null, listOf()),
        "phone" to Job("bills", "bills", "default", true, null, listOf()),
        "insurer" to Job("bills", "insurance", "policy", true, "coverage_type", listOf()),
    )
    val order = listOf("vet", "doctor", "dentist", "school", "childcare", "groomer", "plumber", "electrician", "handyman", "heating_and_cooling", "mechanic", "cleaning", "landscaping", "internet", "electricity", "gas", "water", "phone", "insurer")
    val equipment = mapOf(
        "fridge" to "kitchen",
        "dishwasher" to "kitchen",
        "oven" to "kitchen",
        "furnace" to "systems",
        "air_conditioner" to "systems",
        "water_heater" to "systems",
        "smoke_alarm" to "systems",
        "solar_panels" to "systems",
        "inverter" to "systems",
        "home_battery" to "systems",
        "washer" to "systems",
        "dryer" to "systems",
    )
    val roomKind = "other"
    val roomMatch = "kitchen"
    val roomArea = "kitchen"
    val roomBookmark = "systems"
    val motor = listOf("car", "motorcycle")
}

// assets/lists/appliance-care.json
internal object ApplianceCare {
    val airMonths = 3
    val waterMonths = 6
    val reminderKinds = listOf("furnace", "air_conditioner", "smoke_alarm", "water_heater", "fridge")
    val filterSizes = listOf("16 × 25 × 1", "20 × 25 × 1", "16 × 20 × 1", "20 × 20 × 1", "14 × 20 × 1")
    val defaultPlaces = listOf("Basement", "Garage", "Utility room", "Kitchen", "Attic", "Closet", "Outside")
    val filterPlaces = mapOf<String, List<String>>(
        "filter_location" to listOf("At the unit", "Return grille", "Hall closet", "Ceiling vent"),
        "water_filter_location" to listOf("Inside the fridge", "Top right", "Bottom grille", "Behind the fridge"),
    )
    val places = mapOf<String, List<String>>(
        "solar_panels" to listOf("Roof", "Ground mount", "Carport", "Garage"),
        "inverter" to listOf("Garage", "Utility room", "Basement", "Outside"),
        "home_battery" to listOf("Garage", "Utility room", "Basement", "Outside"),
        "fridge" to listOf("Kitchen", "Garage", "Basement", "Pantry", "Utility room", "Outside"),
        "dishwasher" to listOf("Kitchen", "Garage", "Basement", "Pantry", "Utility room", "Outside"),
        "oven" to listOf("Kitchen", "Garage", "Basement", "Pantry", "Utility room", "Outside"),
        "washer" to listOf("Laundry room", "Utility room", "Basement", "Garage", "Closet", "Kitchen"),
        "dryer" to listOf("Laundry room", "Utility room", "Basement", "Garage", "Closet", "Kitchen"),
    )
    val intervals = 1..12
}

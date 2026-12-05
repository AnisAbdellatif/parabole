package app.parabole.shared

enum class Destination { HOME, LIVE, GUIDE, SEARCH, SETTINGS }

/** Cold start: Live when there is something to resume, Home otherwise (Home also shows the welcome screen when empty). */
fun startDestination(hasSources: Boolean, lastChannel: Long?): Destination =
    if (hasSources && lastChannel != null) Destination.LIVE else Destination.HOME

/** Back from a root destination goes to Home; from Home the app exits. */
fun backTarget(current: Destination): Destination? = if (current == Destination.HOME) null else Destination.HOME

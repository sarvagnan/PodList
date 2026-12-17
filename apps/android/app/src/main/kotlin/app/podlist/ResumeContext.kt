package app.podlist

/** Local to one loaded Entry. Explicit seeks and incoming Positions clear the pause. */
internal class ResumeContext {
    private var pausedAt = 0L
    private var position: Double? = null
    private var replayUntil = 0.0

    fun clear() {
        position = null
        replayUntil = 0.0
    }

    fun pause(at: Long, seconds: Double) {
        if (position != null || seconds <= replayUntil) return
        pausedAt = at
        position = seconds
    }

    fun consume(at: Long, seconds: Double, earliest: Double, boundaries: List<Double>): Double? {
        val paused = position ?: return null
        position = null
        if (!PcmEffects.available) return null
        val target = PcmEffects.resume((at - pausedAt) / 1000.0, paused, seconds, earliest, boundaries.toDoubleArray())
        if (target < 0) return null
        replayUntil = seconds
        return target
    }
}

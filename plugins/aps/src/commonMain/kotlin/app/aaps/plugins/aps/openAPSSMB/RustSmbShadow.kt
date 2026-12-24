package app.aaps.plugins.aps.openAPSSMB

/**
 * Optional bridge to the Rust SMB core (`libaaps_smb_core.so`).
 *
 * The Android app attaches a [Delegate] from `RustSmbBridge` during startup, and only when the
 * native library actually shipped in that build. In every other situation — JVM desktop build, iOS,
 * `androidHostTest`, a build produced without the Rust step — [delegate] stays `null` and the
 * Kotlin code below runs exactly as before.
 *
 * Default mode is shadow: the Kotlin answer is always the one used, the Rust answer is only compared
 * against it and a difference is written to the APS console log. [enforce] is the switch that lets
 * Rust replace the Kotlin answer; it stays off until the shadow log is clean on real data.
 */
object RustSmbShadow {

    /**
     * Implemented on Android by a thin JNI wrapper. Every method mirrors one pure helper of
     * [DetermineBasalSMB]; none of them touches state, clock or I/O.
     */
    interface Delegate {

        /** Clamped rate that may be requested, i.e. `round_basal()` of the clamped input. */
        fun clampRate(
            requestedRate: Double,
            maxBasal: Double,
            maxDailyBasal: Double,
            maxDailySafetyMultiplier: Double,
            currentBasalSafetyMultiplier: Double,
            currentBasal: Double
        ): Double

        /**
         * Which `setTempBasal()` branch applies:
         * 0 NoTempRequired, 1 CancelTemp, 2 DoNothing, 3 NeutralTemp, 4 Temp.
         */
        fun tempCode(
            requestedRate: Double,
            duration: Int,
            maxBasal: Double,
            maxDailyBasal: Double,
            maxDailySafetyMultiplier: Double,
            currentBasalSafetyMultiplier: Double,
            currentBasal: Double,
            skipNeutralTemps: Boolean,
            currentTempRate: Double,
            currentTempDuration: Int
        ): Int

        /** `enable_smb()` as a plain flag. */
        fun enableSmb(
            microBolusAllowed: Boolean,
            allowSmbWithHighTemptarget: Boolean,
            temptargetSet: Boolean,
            targetBg: Double,
            enableSmbAlways: Boolean,
            enableSmbWithCob: Boolean,
            mealCob: Double,
            enableSmbAfterCarbs: Boolean,
            carbs: Double,
            enableSmbWithTemptarget: Boolean
        ): Boolean

        fun zeroTempMinutes(worstCaseInsulinReq: Double, currentBasal: Double): Int

        fun expectedDelta(targetBg: Double, eventualBg: Double, bgi: Double): Double
    }

    @Volatile
    var delegate: Delegate? = null

    /** `false` (default) = observe only. `true` = the Rust answer wins. */
    @Volatile
    var enforce: Boolean = false

    val active: Boolean get() = delegate != null

    /**
     * One `calls/mismatches` line is written every this many comparisons, so a multi-day shadow run
     * can be read off the APS log instead of grepping single mismatch lines. With the 5 min loop,
     * 12 comparisons is roughly one line per hour.
     */
    var reportEvery: Int = 12

    /** Helpers that are actually wired into [DetermineBasalSMB]; a name outside this list is still logged. */
    private val helpers = listOf("clampRate", "zeroTempMinutes", "enable_smb")
    private val calls = IntArray(helpers.size)
    private val mismatches = IntArray(helpers.size)
    private var sinceReport = 0
    private val pending = ArrayList<String>()

    /**
     * Compares one answer. The Kotlin answer is returned whenever the two disagree, and also while
     * [enforce] is off; the Rust answer is only returned when it agrees and [enforce] is on.
     *
     * Called from the APS worker thread only, so the counters are plain fields.
     */
    fun compareDouble(helper: String, kotlinAnswer: Double, rustAnswer: Double, context: String): Double =
        if (record(helper, kotlinAnswer == rustAnswer, "kotlin=$kotlinAnswer rust=$rustAnswer" + suffix(context)) && enforce) rustAnswer
        else kotlinAnswer

    fun compareInt(helper: String, kotlinAnswer: Int, rustAnswer: Int, context: String): Int =
        if (record(helper, kotlinAnswer == rustAnswer, "kotlin=$kotlinAnswer rust=$rustAnswer" + suffix(context)) && enforce) rustAnswer
        else kotlinAnswer

    fun compareBoolean(helper: String, kotlinAnswer: Boolean, rustAnswer: Boolean, context: String): Boolean =
        if (record(helper, kotlinAnswer == rustAnswer, "kotlin=$kotlinAnswer rust=$rustAnswer" + suffix(context)) && enforce) rustAnswer
        else kotlinAnswer

    /** Current `calls/mismatches` per helper, for the periodic log line and for diagnostics. */
    fun snapshot(): String =
        "rust-smb shadow: " + helpers.indices.joinToString(", ") { "${helpers[it]} ${calls[it]}/${mismatches[it]}" } + " enforce=$enforce"

    /** Takes whatever has to be written to the APS console since the last call. */
    fun takePendingMessages(): List<String> {
        if (pending.isEmpty()) return emptyList()
        val out = ArrayList<String>(pending)
        pending.clear()
        return out
    }

    private fun record(helper: String, same: Boolean, detail: String): Boolean {
        val i = helpers.indexOf(helper)
        if (i >= 0) calls[i]++
        if (!same) {
            if (i >= 0) mismatches[i]++
            pending.add("rust-smb mismatch $helper: $detail")
        }
        sinceReport++
        if (reportEvery > 0 && sinceReport >= reportEvery) {
            pending.add(snapshot())
            sinceReport = 0
        }
        return same
    }

    private fun suffix(context: String): String = if (context.isEmpty()) "" else " $context"
}

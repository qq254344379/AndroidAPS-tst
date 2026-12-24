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
 * against it and a difference is written to the APS console log. Takeover is per helper, see
 * [enforceEnableSmb], [enforceZeroTempMinutes] and [enforceClampRate]; each stays off until the shadow
 * log for that helper is clean on real data.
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

    /**
     * Per helper takeover switches, all `false` (shadow) by default. A helper whose switch is on lets the
     * Rust answer replace the Kotlin one — but only while the two agree, so a disagreement can never change
     * the outcome. `OpenAPSSMBPlugin` refreshes all three from preferences once per loop, so flipping a
     * switch in the settings screen applies on the next APS run without a restart.
     */
    @Volatile
    var enforceEnableSmb: Boolean = false

    @Volatile
    var enforceZeroTempMinutes: Boolean = false

    @Volatile
    var enforceClampRate: Boolean = false

    /** `true` when every wired helper is answered by Rust. */
    val enforceAll: Boolean get() = enforceEnableSmb && enforceZeroTempMinutes && enforceClampRate

    /** Switch state of one helper. A name that is not wired is never enforced. */
    fun enforced(helper: String): Boolean = when (helper) {
        "enable_smb"      -> enforceEnableSmb
        "zeroTempMinutes" -> enforceZeroTempMinutes
        "clampRate"       -> enforceClampRate
        else              -> false
    }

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
     * Compares one answer. The Kotlin answer is returned whenever the two disagree, and also while that
     * helper's switch is off; the Rust answer is only returned when it agrees and the switch is on.
     *
     * Called from the APS worker thread only, so the counters are plain fields.
     */
    fun compareDouble(helper: String, kotlinAnswer: Double, rustAnswer: Double, context: String): Double =
        if (record(helper, kotlinAnswer == rustAnswer, "kotlin=$kotlinAnswer rust=$rustAnswer" + suffix(context)) && enforced(helper)) rustAnswer
        else kotlinAnswer

    fun compareInt(helper: String, kotlinAnswer: Int, rustAnswer: Int, context: String): Int =
        if (record(helper, kotlinAnswer == rustAnswer, "kotlin=$kotlinAnswer rust=$rustAnswer" + suffix(context)) && enforced(helper)) rustAnswer
        else kotlinAnswer

    fun compareBoolean(helper: String, kotlinAnswer: Boolean, rustAnswer: Boolean, context: String): Boolean =
        if (record(helper, kotlinAnswer == rustAnswer, "kotlin=$kotlinAnswer rust=$rustAnswer" + suffix(context)) && enforced(helper)) rustAnswer
        else kotlinAnswer

    /** Current `calls/mismatches` per helper, for the periodic log line and for diagnostics. */
    fun snapshot(): String =
        "rust-smb shadow: " + helpers.indices.joinToString(", ") { "${helpers[it]} ${calls[it]}/${mismatches[it]}" } +
            " enforce=" + helpers.joinToString(",", "[", "]") { "$it=${enforced(it)}" }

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

package org.homefellow.app

import org.homefellow.app.core.BuiltInApp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import org.homefellow.app.ask.AskSessionEngine
import org.homefellow.app.ask.HubAskSession
import org.homefellow.app.ask.PrefsHubAskKeeper
import org.homefellow.app.family.PersonalDrafts
import org.homefellow.app.family.ChoresTodayKept
import org.homefellow.app.family.ListsPlace
import org.homefellow.app.home.HomeKept
import org.homefellow.app.today.RemindersAskState
import org.homefellow.app.screen.ScreenModel
import org.homefellow.app.today.TodayController

/** Survives tab switches and rotation. Only the coordinator and sync outlive a change of access. */
internal class HomePresentation(model: HomeModel, parent: CoroutineScope) {
    val scope = CoroutineScope(parent.coroutineContext + SupervisorJob(parent.coroutineContext[Job]))
    val today = TodayController(model, scope)
    val home by lazy { HomeKept() }
    var lists = ListsPlace()
        private set
    var chores = ChoresTodayKept()
        private set
    val reminderPrompt = RemindersAskState()
    val drafts = PersonalDrafts()
    val ask = AskSessionEngine(scope)
    val hubAsk by lazy {
        HubAskSession(scope, PrefsHubAskKeeper(model.getApplication(), model.state.value.access))
    }
    val screen by lazy {
        ScreenModel(model.getApplication(), scope, model.state.value.accessRevision)
    }

    fun reconcileApps(previous: DeviceApps, next: DeviceApps) {
        if (previous.active == next.active) return
        today.lastBoard = null
        if (BuiltInApp.Lists in previous.active && BuiltInApp.Lists !in next.active) {
            lists = ListsPlace()
            drafts.forgetLists()
        }
        if (BuiltInApp.Chores in previous.active && BuiltInApp.Chores !in next.active) chores = ChoresTodayKept()
    }

    fun cancel() = scope.cancel()
}

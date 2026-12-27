import { createRouter, createWebHistory } from 'vue-router'

import { useAuthStore } from '../stores/auth'
import { useSchoolYearsStore } from '../stores/schoolYears'
import AccountView from '../views/AccountView.vue'
import AnnualPlanView from '../views/AnnualPlanView.vue'
import CatalogsView from '../views/CatalogsView.vue'
import CatalogView from '../views/CatalogView.vue'
import ConfirmView from '../views/ConfirmView.vue'
import LearningGroupsView from '../views/LearningGroupsView.vue'
import LearningGroupView from '../views/LearningGroupView.vue'
import LessonRecordsView from '../views/LessonRecordsView.vue'
import LoginView from '../views/LoginView.vue'
import OwnCompetenciesView from '../views/OwnCompetenciesView.vue'
import PhrasesView from '../views/PhrasesView.vue'
import RatingView from '../views/RatingView.vue'
import ReportTextListView from '../views/ReportTextListView.vue'
import ReportTextsView from '../views/ReportTextsView.vue'
import SchoolClassesView from '../views/SchoolClassesView.vue'
import SchoolYearsView from '../views/SchoolYearsView.vue'
import SchoolYearView from '../views/SchoolYearView.vue'
import StudentView from '../views/StudentView.vue'
import StudentsView from '../views/StudentsView.vue'
import SubjectsView from '../views/SubjectsView.vue'
import TechniquesView from '../views/TechniquesView.vue'
import TimetableView from '../views/TimetableView.vue'
import TopicAreasView from '../views/TopicAreasView.vue'
import WeekView from '../views/WeekView.vue'

// Leads from the start page to the week. Without a school year, or if the
// list cannot be loaded, the school years open.
async function openHome() {
  const schoolYears = useSchoolYearsStore()
  if (schoolYears.list === null) {
    await schoolYears.loadList()
  }
  const year = schoolYears.running
  return year ? { name: 'week', params: { yearId: year.id } } : { name: 'schoolYears' }
}

const router = createRouter({
  history: createWebHistory(),
  routes: [
    // The start page is the week of the current school year. `openHome`
    // always leads on, so the component is never shown.
    { path: '/', name: 'home', component: SchoolYearsView, beforeEnter: openHome },
    { path: '/schuljahre', name: 'schoolYears', component: SchoolYearsView },
    // Pages of one school year carry its id as `yearId`. The header reads it.
    { path: '/schuljahre/:yearId(\\d+)', name: 'schoolYear', component: SchoolYearView },
    { path: '/schuljahre/:yearId(\\d+)/schueler', name: 'students', component: StudentsView },
    {
      // The overview covers all school years. The id only keeps the header
      // on the school year it was opened from.
      path: '/schuljahre/:yearId(\\d+)/schueler/:studentId(\\d+)',
      name: 'student',
      component: StudentView,
    },
    {
      path: '/schuljahre/:yearId(\\d+)/lerngruppen',
      name: 'learningGroups',
      component: LearningGroupsView,
    },
    {
      path: '/schuljahre/:yearId(\\d+)/lerngruppen/:groupId(\\d+)',
      name: 'learningGroup',
      component: LearningGroupView,
    },
    {
      path: '/schuljahre/:yearId(\\d+)/lerngruppen/:groupId(\\d+)/jahresplan',
      name: 'annualPlan',
      component: AnnualPlanView,
    },
    {
      path: '/schuljahre/:yearId(\\d+)/lerngruppen/:groupId(\\d+)/nachweise',
      name: 'lessonRecords',
      component: LessonRecordsView,
    },
    {
      // The report type and the student stand in the query as `art` and
      // `schueler`.
      path: '/schuljahre/:yearId(\\d+)/lerngruppen/:groupId(\\d+)/zeugnistexte',
      name: 'reportTexts',
      component: ReportTextsView,
    },
    {
      // Needs the report type as `art`, too.
      path: '/schuljahre/:yearId(\\d+)/lerngruppen/:groupId(\\d+)/zeugnistexte/ausgabe',
      name: 'reportTextList',
      component: ReportTextListView,
    },
    {
      // Without a date the week of today or of the next school day opens.
      path: '/schuljahre/:yearId(\\d+)/woche/:date(\\d{4}-\\d{2}-\\d{2})?',
      name: 'week',
      component: WeekView,
    },
    {
      path: '/schuljahre/:yearId(\\d+)/bloecke/:blockId(\\d+)/bewertung',
      name: 'rating',
      component: RatingView,
    },
    {
      path: '/schuljahre/:yearId(\\d+)/stundenplan',
      name: 'timetable',
      component: TimetableView,
    },
    { path: '/faecher', name: 'subjects', component: SubjectsView },
    { path: '/klassen', name: 'schoolClasses', component: SchoolClassesView },
    { path: '/themenbereiche', name: 'topicAreas', component: TopicAreasView },
    { path: '/arbeitstechniken', name: 'techniques', component: TechniquesView },
    { path: '/kataloge', name: 'catalogs', component: CatalogsView },
    { path: '/kataloge/eigene', name: 'ownCompetencies', component: OwnCompetenciesView },
    { path: '/kataloge/:catalogId(\\d+)', name: 'catalog', component: CatalogView },
    { path: '/zeugnissaetze', name: 'phrases', component: PhrasesView },
    { path: '/konto', name: 'account', component: AccountView },
    { path: '/anmelden', name: 'login', component: LoginView, meta: { public: true } },
    // The path is part of every login link. Keep it in step with the backend.
    {
      path: '/anmelden/bestaetigen',
      name: 'confirm',
      component: ConfirmView,
      meta: { public: true },
    },
    // Unknown addresses lead to the start page.
    { path: '/:rest(.*)*', redirect: { name: 'home' } },
  ],
})

// Every page needs a session unless it is marked as public.
router.beforeEach(async (to) => {
  const auth = useAuthStore()
  if (auth.status === 'unknown') {
    await auth.load()
  }

  if (!to.meta.public && !auth.isSignedIn) {
    return { name: 'login' }
  }
  if (to.name === 'login' && auth.isSignedIn) {
    return { name: 'home' }
  }
})

export default router

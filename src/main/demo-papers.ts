// Curated demo records from Europe PMC / Crossref metadata (fetched 2026-11-06).
// Only used for the explicitly labelled sample project; these are real publications.
import type { ImportRecord } from '../shared/types'

export interface DemoPaper extends ImportRecord {
  tags: string[]
  readingStatus: 'unread' | 'reading' | 'read'
  starred: boolean
  citationCount: number | null
}

export const DEMO_PAPERS: DemoPaper[] = [
  {
    "title": "Sleep Duration and Executive Function in Adults",
    "authors": [
      "Sen A",
      "Tai XY"
    ],
    "year": 2023,
    "venue": "Current Neurology and Neuroscience Reports",
    "doi": "10.1007/s11910-023-01309-8",
    "abstract": "Purpose of review To review the literature examining the relationship between sleep and cognition, specifically examining the sub-domain of executive function. We explore the impact of sleep deprivation and the important question of how much sleep is required for optimal cognitive performance. We consider how other sleep metrics, such as sleep quality, may be a more meaningful measure of sleep. We then discuss the putative mechanisms between sleep and cognition followed by their contribution to developing dementia. Recent findings Sleep duration and executive function display a quadratic relationship. This suggests an optimal amount of sleep is required for daily cognitive processes. Poor sleep efficiency and sleep fragmentation are linked with poorer executive function and increased risk of dementia during follow-up. Sleep quality may therefore be more important than absolute duration. Biological mechanisms which may underpin the relationship between sleep and cognition include brain structural and functional changes as well as disruption of the glymphatic system. Sleep is an important modifiable lifestyle factor to improve daily cognition and, possibly, reduce the risk of developing dementia. The impact of optimal sleep duration and sleep quality may have important implications for every ageing individual.",
    "url": "https://doi.org/10.1007/s11910-023-01309-8",
    "pdfUrl": "https://doi.org/10.1007/s11910-023-01309-8",
    "source": "campus",
    "openAccess": true,
    "citationCount": null,
    "tags": [
      "睡眠限制",
      "执行功能",
      "综述"
    ],
    "readingStatus": "read",
    "starred": true,
    "metadata": {
      "demo": true,
      "importFormat": "curated",
      "journal": "Current Neurology and Neuroscience Reports"
    }
  },
  {
    "title": "Effects of sleep deprivation on cognition",
    "authors": [
      "Killgore WD"
    ],
    "year": 2010,
    "venue": "Progress in Brain Research",
    "doi": "10.1016/B978-0-444-53702-7.00007-5",
    "abstract": "Sleep deprivation is commonplace in modern society, but its far-reaching effects on cognitive performance are only beginning to be understood from a scientific perspective. While there is broad consensus that insufficient sleep leads to a general slowing of response speed and increased variability in performance, particularly for simple measures of alertness, attention and vigilance, there is much less agreement about the effects of sleep deprivation on many higher level cognitive capacities, including perception, memory and executive functions. Central to this debate has been the question of whether sleep deprivation affects nearly all cognitive capacities in a global manner through degraded alertness and attention, or whether sleep loss specifically impairs some aspects of cognition more than others. Neuroimaging evidence has implicated the prefrontal cortex as a brain region that may be particularly susceptible to the effects of sleep loss, but perplexingly, executive function tasks that putatively measure prefrontal functioning have yielded inconsistent findings within the context of sleep deprivation. Whereas many convergent and rule-based reasoning, decision making and planning tasks are relatively unaffected by sleep loss, more creative, divergent and innovative aspects of cognition do appear to be degraded by lack of sleep. Emerging evidence suggests that some aspects of higher level cognitive capacities remain degraded by sleep deprivation despite restoration of alertness and vigilance with stimulant countermeasures, suggesting that sleep loss may affect specific cognitive systems above and beyond the effects produced by global cognitive declines or impaired attentional processes. Finally, the role of emotion as a critical facet of cognition has received increasing attention in recent years and mounting evidence suggests that sleep deprivation may particularly affect cognitive systems that rely on emotional data. Thus, the extent to which sleep deprivation affects a particular cognitive process may depend on several factors, including the magnitude of global decline in general alertness and attention, the degree to which the specific cognitive function depends on emotion-processing networks, and the extent to which that cognitive process can draw upon associated cortical regions for compensatory support.",
    "url": "https://doi.org/10.1016/B978-0-444-53702-7.00007-5",
    "pdfUrl": null,
    "source": "campus",
    "openAccess": false,
    "citationCount": null,
    "tags": [
      "睡眠限制",
      "执行功能",
      "综述"
    ],
    "readingStatus": "read",
    "starred": false,
    "metadata": {
      "demo": true,
      "importFormat": "curated",
      "journal": "Progress in Brain Research"
    }
  },
  {
    "title": "Neurocognitive consequences of sleep deprivation",
    "authors": [
      "Durmer JS",
      "Dinges DF"
    ],
    "year": 2005,
    "venue": "Seminars in Neurology",
    "doi": "10.1055/s-2005-867080",
    "abstract": "Deficits in daytime performance due to sleep loss are experienced universally and associated with a significant social, financial, and human cost. Microsleeps, sleep attacks, and lapses in cognition increase with sleep loss as a function of state instability. Sleep deprivation studies repeatedly show a variable (negative) impact on mood, cognitive performance, and motor function due to an increasing sleep propensity and destabilization of the wake state. Specific neurocognitive domains including executive attention, working memory, and divergent higher cognitive functions are particularly vulnerable to sleep loss. In humans, functional metabolic and neurophysiological studies demonstrate that neural systems involved in executive function (i.e., prefrontal cortex) are more susceptible to sleep deprivation in some individuals than others. Recent chronic partial sleep deprivation experiments, which more closely replicate sleep loss in society, demonstrate that profound neurocognitive deficits accumulate over time in the face of subjective adaptation to the sensation of sleepiness. Sleep deprivation associated with disease-related sleep fragmentation (i.e., sleep apnea and restless legs syndrome) also results in neurocognitive performance decrements similar to those seen in sleep restriction studies. Performance deficits associated with sleep disorders are often viewed as a simple function of disease severity; however, recent experiments suggest that individual vulnerability to sleep loss may play a more critical role than previously thought.",
    "url": "https://doi.org/10.1055/s-2005-867080",
    "pdfUrl": null,
    "source": "campus",
    "openAccess": false,
    "citationCount": null,
    "tags": [
      "睡眠限制",
      "执行功能",
      "综述"
    ],
    "readingStatus": "read",
    "starred": false,
    "metadata": {
      "demo": true,
      "importFormat": "curated",
      "journal": "Seminars in Neurology"
    }
  },
  {
    "title": "The effects of insufficient sleep and adequate sleep on cognitive function in healthy adults",
    "authors": [
      "Zimmerman ME",
      "Benasi G",
      "Hale C",
      "Yeung LK",
      "Cochran J",
      "Brickman AM",
      "St-Onge MP"
    ],
    "year": 2024,
    "venue": "Sleep Health",
    "doi": "10.1016/j.sleh.2023.11.011",
    "abstract": "Study objectives Although sleep affects a range of waking behaviors, the majority of studies have focused on sleep loss with relatively little attention on sustained periods of adequate sleep. The goal of this study was to use an experimental design to examine the effect of both of these sleep patterns on cognitive performance in healthy adults. Methods This study used a randomized crossover design. Participants who regularly slept 7-9 hours/night completed two 6-week intervention conditions, adequate sleep (maintenance of habitual bed/wake times) and insufficient sleep (reduction in sleep of 1.5 hours relative to adequate sleep), separated by a 2-6weeks (median=43days) washout period. Cognitive functioning was evaluated at baseline and endpoint of each intervention using the NIH Toolbox Cognition Battery. General linear models contrasted scores following each condition to the baseline of the first condition; the baseline of the second condition was included to evaluate practice effects. Results Sixty-five participants (age 35.9 ± 4.9years, 89% women, 52% non-White race/ethnicity) completed study procedures. There was improvement in performance on the List Sorting Working Memory task after the adequate sleep condition that exceeded practice effects. Cognitive performance after insufficient sleep did not reach the level expected with practice and did not differ from baseline. A similar pattern was found on the Flanker Inhibitory Control and Attention task. Conclusions These findings contribute to our understanding of the complex interplay between sleep and cognition and demonstrate that consistent, stable sleep of at least 7 hours/night improves working memory and response inhibition in healthy adults. Clinical trial registration The manuscript reports on data from two clinical trials: Impact of Sleep Restriction on Performance in Adults (URL: https://clinicaltrials.gov/ct2/show/NCT02960776, ID Number: NCT02960776) and Impact of Sleep Restriction in Women (URL: https://clinicaltrials.gov/ct2/show/NCT02835261, ID Number: NCT02835261).",
    "url": "https://doi.org/10.1016/j.sleh.2023.11.011",
    "pdfUrl": null,
    "source": "campus",
    "openAccess": false,
    "citationCount": null,
    "tags": [
      "睡眠限制",
      "执行功能",
      "综述"
    ],
    "readingStatus": "reading",
    "starred": true,
    "metadata": {
      "demo": true,
      "importFormat": "curated",
      "journal": "Sleep Health"
    }
  },
  {
    "title": "Impact of one night of sleep restriction on sleepiness and cognitive function: A systematic review and meta-analysis",
    "authors": [
      "Wüst LN",
      "Capdevila NC",
      "Lane LT",
      "Reichert CF",
      "Lasauskaite R"
    ],
    "year": 2024,
    "venue": "Sleep Medicine Reviews",
    "doi": "10.1016/j.smrv.2024.101940",
    "abstract": "Detrimental consequences of chronic sleep restriction on cognitive function are well established in the literature. However, effects of a single night of sleep restriction remain equivocal. Therefore, we synthesized data from 44 studies to investigate effects of sleep restriction to 2-6 h sleep opportunity on sleepiness and cognition in this meta-analysis. We investigated subjective sleepiness, sustained attention, choice reaction time, cognitive throughput, working memory, and inhibitory control. Results revealed a significant increase in subjective sleepiness following one night of sleep restriction (Standardized Mean Difference (SMD) = 0.986, p 0.090). We did not find significant effects on choice reaction time, cognitive throughput, working memory, or inhibitory control. Overall, results suggest that a single night of restricted sleep can increase subjective sleepiness and impair sustained attention, a cognitive function crucial for everyday tasks such as driving.",
    "url": "https://doi.org/10.1016/j.smrv.2024.101940",
    "pdfUrl": null,
    "source": "campus",
    "openAccess": false,
    "citationCount": null,
    "tags": [
      "睡眠限制",
      "执行功能",
      "综述"
    ],
    "readingStatus": "read",
    "starred": true,
    "metadata": {
      "demo": true,
      "importFormat": "curated",
      "journal": "Sleep Medicine Reviews"
    }
  },
  {
    "title": "Cognitive Performance, Sleepiness, and Mood in Partially Sleep Deprived Adolescents: The Need for Sleep Study",
    "authors": [
      "Lo JC",
      "Ong JL",
      "Leong RL",
      "Gooley JJ",
      "Chee MW"
    ],
    "year": 2016,
    "venue": "Sleep",
    "doi": "10.5665/sleep.5552",
    "abstract": "Study objectives To investigate the effects of sleep restriction (7 nights of 5 h time in bed [TIB]) on cognitive performance, subjective sleepiness, and mood in adolescents. Methods A parallel-group design was adopted in the Need for Sleep Study. Fifty-six healthy adolescents (25 males, age = 15-19 y) who studied in top high schools and were not habitual short sleepers were randomly assigned to Sleep Restriction (SR) or Control groups. Participants underwent a 2-w protocol consisting of 3 baseline nights (TIB = 9 h), 7 nights of sleep opportunity manipulation (TIB = 5 h for the SR and 9 h for the control groups), and 3 nights of recovery sleep (TIB = 9 h) at a boarding school. A cognitive test battery was administered three times each day. Results During the manipulation period, the SR group demonstrated incremental deterioration in sustained attention, working memory and executive function, increase in subjective sleepiness, and decrease in positive mood. Subjective sleepiness and sustained attention did not return to baseline levels even after 2 recovery nights. In contrast, the control group maintained baseline levels of cognitive performance, subjective sleepiness, and mood throughout the study. Incremental improvement in speed of processing, as a result of repeated testing and learning, was observed in the control group but was attenuated in the sleep-restricted participants, who, despite two recovery sleep episodes, continued to perform worse than the control participants. Conclusions A week of partial sleep deprivation impairs a wide range of cognitive functions, subjective alertness, and mood even in high-performing high school adolescents. Some measures do not recover fully even after 2 nights of recovery sleep. Commentary A commentary on this article appears in this issue on page 497.",
    "url": "https://doi.org/10.5665/sleep.5552",
    "pdfUrl": null,
    "source": "campus",
    "openAccess": false,
    "citationCount": null,
    "tags": [
      "睡眠限制",
      "执行功能",
      "实证研究"
    ],
    "readingStatus": "reading",
    "starred": false,
    "metadata": {
      "demo": true,
      "importFormat": "curated",
      "journal": "Sleep"
    }
  },
  {
    "title": "Effects of sleep deprivation on cognitive and physical performance in university students",
    "authors": [
      "Patrick Y",
      "Lee A",
      "Raha O",
      "Pillai K",
      "Gupta S",
      "Sethi S",
      "Mukeshimana F",
      "Gerard L",
      "Moghal MU",
      "Saleh SN",
      "Smith SF",
      "Morrell MJ",
      "Moss J"
    ],
    "year": 2017,
    "venue": "Sleep and Biological Rhythms",
    "doi": "10.1007/s41105-017-0099-5",
    "abstract": "Sleep deprivation is common among university students, and has been associated with poor academic performance and physical dysfunction. However, current literature has a narrow focus in regard to domains tested, this study aimed to investigate the effects of a night of sleep deprivation on cognitive and physical performance in students. A randomized controlled crossover study was carried out with 64 participants [58% male ( n = 37); 22 ± 4 years old (mean ± SD)]. Participants were randomized into two conditions: normal sleep or one night sleep deprivation. Sleep deprivation was monitored using an online time-stamped questionnaire at 45 min intervals, completed in the participants' homes. The outcomes were cognitive: working memory (Simon game© derivative), executive function (Stroop test); and physical: reaction time (ruler drop testing), lung function (spirometry), rate of perceived exertion, heart rate, and blood pressure during submaximal cardiopulmonary exercise testing. Data were analysed using paired two-tailed T tests and MANOVA. Reaction time and systolic blood pressure post-exercise were significantly increased following sleep deprivation (mean ± SD change: reaction time: 0.15 ± 0.04 s, p = 0.003; systolic BP: 6 ± 17 mmHg, p = 0.012). No significant differences were found in other variables. Reaction time and vascular response to exercise were significantly affected by sleep deprivation in university students, whilst other cognitive and cardiopulmonary measures showed no significant changes. These findings indicate that acute sleep deprivation can have an impact on physical but not cognitive ability in young healthy university students. Further research is needed to identify mechanisms of change and the impact of longer term sleep deprivation in this population.",
    "url": "https://doi.org/10.1007/s41105-017-0099-5",
    "pdfUrl": "https://doi.org/10.1007/s41105-017-0099-5",
    "source": "campus",
    "openAccess": true,
    "citationCount": null,
    "tags": [
      "睡眠限制",
      "执行功能",
      "实证研究"
    ],
    "readingStatus": "unread",
    "starred": true,
    "metadata": {
      "demo": true,
      "importFormat": "curated",
      "journal": "Sleep and Biological Rhythms"
    }
  },
  {
    "title": "The impairments of sleep loss on core executive functions: General and task-specific effects",
    "authors": [
      "Cao Y",
      "Xie T",
      "Ma N"
    ],
    "year": 2025,
    "venue": "Sleep Medicine Reviews",
    "doi": "10.1016/j.smrv.2025.102163",
    "abstract": "This meta-analysis quantified the impact of sleep loss (including both total sleep deprivation and partial sleep restriction) on core components of executive function: working memory, inhibitory control, and cognitive flexibility. A systematic search of Scopus, Web of Science, and PubMed identified 79 relevant publications. Using random-effects models, pooled effect sizes for reaction time and accuracy metrics were estimated separately within each task category. All reaction time metrics, except for cognitive flexibility, increased significantly following sleep loss, with medium to near-large effect sizes. Analysis of accuracy metrics revealed medium to large effect sizes on task-switching and task-repeat performance of cognitive flexibility, as well as on working memory maintenance, whereas a small effect size was observed on resolving interference inhibition. These findings highlight pervasive damage to all executive function components and suggest that the impaired common factor of executive functions may underpin sleep loss-related deterioration. Furthermore, the discrepancies between reaction time and accuracy effect sizes indicate opposite speed-accuracy trade-offs following sleep loss between interference inhibition and cognitive flexibility. This study provides essential evidence for understanding how sleep loss affects different components of executive function, emphasizing the importance of exploring sleep loss-related impairments from a comprehensive perspective.",
    "url": "https://doi.org/10.1016/j.smrv.2025.102163",
    "pdfUrl": null,
    "source": "campus",
    "openAccess": false,
    "citationCount": null,
    "tags": [
      "睡眠限制",
      "执行功能",
      "实证研究"
    ],
    "readingStatus": "unread",
    "starred": true,
    "metadata": {
      "demo": true,
      "importFormat": "curated",
      "journal": "Sleep Medicine Reviews"
    }
  },
  {
    "title": "Sleep deprivation impairs inhibitory control during wakefulness in adult sleepwalkers",
    "authors": [
      "Labelle MA",
      "Dang-Vu TT",
      "Petit D",
      "Desautels A",
      "Montplaisir J",
      "Zadra A"
    ],
    "year": 2015,
    "venue": "Journal of Sleep Research",
    "doi": "10.1111/jsr.12315",
    "abstract": "Sleepwalkers often complain of excessive daytime somnolence. Although excessive daytime somnolence has been associated with cognitive impairment in several sleep disorders, very few data exist concerning sleepwalking. This study aimed to investigate daytime cognitive functioning in adults diagnosed with idiopathic sleepwalking. Fifteen sleepwalkers and 15 matched controls were administered the Continuous Performance Test and Stroop Colour-Word Test in the morning after an overnight polysomnographic assessment. Participants were tested a week later on the same neuropsychological battery, but after 25 h of sleep deprivation, a procedure known to precipitate sleepwalking episodes during subsequent recovery sleep. There were no significant differences between sleepwalkers and controls on any of the cognitive tests administered under normal waking conditions. Testing following sleep deprivation revealed significant impairment in sleepwalkers' executive functions related to inhibitory control, as they made more errors than controls on the Stroop Colour-Word Test and more commission errors on the Continuous Performance Test. Sleepwalkers' scores on measures of executive functions were not associated with self-reported sleepiness or indices of sleep fragmentation from baseline polysomnographic recordings. The results support the idea that sleepwalking involves daytime consequences and suggest that these may also include cognitive impairments in the form of disrupted inhibitory control following sleep deprivation. These disruptions may represent a daytime expression of sleepwalking's pathophysiological mechanisms.",
    "url": "https://doi.org/10.1111/jsr.12315",
    "pdfUrl": null,
    "source": "campus",
    "openAccess": false,
    "citationCount": null,
    "tags": [
      "睡眠限制",
      "执行功能",
      "实证研究"
    ],
    "readingStatus": "unread",
    "starred": false,
    "metadata": {
      "demo": true,
      "importFormat": "curated",
      "journal": "Journal of Sleep Research"
    }
  },
  {
    "title": "Sleep deprivation effects on basic cognitive processes: which components of attention, working memory, and executive functions are more susceptible to the lack of sleep?",
    "authors": [
      "García A",
      "Angel JD",
      "Borrani J",
      "Ramirez C",
      "Valdez P"
    ],
    "year": 2021,
    "venue": "Sleep Science",
    "doi": "10.5935/1984-0063.20200049",
    "abstract": "Introduction Sleep deprived people have difficulties to perform daily activities. Their performance depends on three basic cognitive processes: attention, working memory, and executive functions. Objectives The aim of this study was to identify which speciﬁc components of these cognitive processes are more susceptible to a 24-h sleep deprivation period. Material and methods Participants were 23 undergraduate students assigned to one of two groups: a control group (n=11, age=18.73±1.62 years) and a sleep deprivation group (n=12, age=18.08±1.16 years). After sleeping freely, control group participants performed a continuous performance task to evaluate the components of attention, a phonological and a visuospatial tasks to record these components of working memory, and a Stroop-like task to assess cognitive inhibition and ﬂexibility, two components of executive functions, at noon for 3 days. Whereas, the sleep deprivation group participants performed the same tasks at noon: after sleeping freely for one night, after a 24-h sleep deprivation, and after one recovery night. Results After the sleep deprivation, participants had a signiﬁcant reduction in tonic alertness, selective and sustained attention, components of attention; and in cognitive inhibition, component of executive functions. Conclusion A 24-h sleep deprivation period reduces several speciﬁc components of the basic cognitive processes, which are crucial for performing many everyday activities, thus increasing the risk of errors and accidents.",
    "url": "https://doi.org/10.5935/1984-0063.20200049",
    "pdfUrl": "https://doi.org/10.5935/1984-0063.20200049",
    "source": "campus",
    "openAccess": true,
    "citationCount": null,
    "tags": [
      "睡眠限制",
      "执行功能",
      "实证研究"
    ],
    "readingStatus": "unread",
    "starred": false,
    "metadata": {
      "demo": true,
      "importFormat": "curated",
      "journal": "Sleep Science"
    }
  }
]

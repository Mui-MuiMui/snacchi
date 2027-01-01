package app.snacchi.site

import kotlin.math.abs

/**
 * 横並びのカラムで、サイトの上の指の動きが縦か横か。動き始めで決めたら、指を離すまで変えない。
 * 縦ならサイトのスクロール、横ならカラムの列のスクロールになる
 */
enum class DragAxis {
    Undecided, Vertical, Sideways;

    companion object {
        // 操作感は、この 3 つで調整する

        /** 縦にこれだけ動いたら、縦に決める（dp）。小さいほど、縦に決まりやすい */
        const val VERTICAL = 10f

        /** 横にこれだけ動くまで、カラムの列は動かない（dp）。大きいほど、横に動きにくい */
        const val SIDEWAYS = 20f

        /** 横が縦の何倍なら横とみなすか。大きいほど、斜めの動きが縦になる */
        const val STEEP = 2f

        /** 指を置いた場所からの動き（dp）で決める */
        fun of(dx: Float, dy: Float): DragAxis {
            val h = abs(dx)
            val v = abs(dy)
            return when {
                v <= VERTICAL && h < SIDEWAYS -> Undecided
                h < v * STEEP -> Vertical
                h < SIDEWAYS -> Undecided
                else -> Sideways
            }
        }
    }
}

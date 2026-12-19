#include <algorithm>
#include <array>
#include <chrono>
#include <cmath>
#include <fstream>
#include <iostream>
#include <stdexcept>
#include <string>
#include <vector>

#include "force/force_kernel.h"
#include "casadi/oracle.h"

extern "C" void bela_eval_point(const double*, double*);
constexpr size_t N = BENCH_INPUTS, M = BENCH_RESIDUALS;
extern "C" void sympy_point(const double*, double*);
constexpr size_t timing_points = 1024, outputs = M * (N + 1);
using Input = std::array<double, N>;
using Output = std::array<double, outputs>;
using Kernel = void (*)(const double*, double*);

void force_point(const double* in, double* out) {
    const Eigen::Map<const Eigen::Matrix<double, N, 1>> p(in);
    Eigen::Map<Eigen::Matrix<double, outputs, 1>> y(out);
    y = sym::ForceKernel<double>(p);
}

void oracle_point(const double* in, double* out) {
    const double* arg[casadi_kernel_SZ_ARG] = {in};
    double* res[casadi_kernel_SZ_RES] = {out};
    std::array<casadi_int, casadi_kernel_SZ_IW> iw;
    std::array<casadi_real, casadi_kernel_SZ_W> w;
    if (casadi_kernel(arg, res, iw.data(), w.data(), 0) != 0) {
        throw std::runtime_error("CasADi kernel failed");
    }
}

int main(int argc, char** argv) {
    if (argc != 2) throw std::runtime_error("Expected point count");
    const size_t points = std::stoul(argv[1]);
    if (points < timing_points) throw std::runtime_error("Not enough timing points");
    std::vector<Input> inputs(points);
    std::ifstream data("points.bin", std::ios::binary);
    for (auto& p : inputs) data.read(reinterpret_cast<char*>(p.data()), N * sizeof(double));
    if (!data || data.peek() != std::char_traits<char>::eof()) {
        throw std::runtime_error("Unexpected input data size");
    }
    constexpr std::array<Kernel, 4> kernels = {bela_eval_point, sympy_point, force_point, oracle_point};
    const char* names[] = {"bela", "SymPy", "SymForce", "CasADi"};
    for (size_t k = 0; k < kernels.size(); ++k) {
        std::ofstream result(std::string(names[k]) + ".bin", std::ios::binary);
        for (const auto& p : inputs) {
            Output out;
            out.fill(std::nan(""));
            kernels[k](p.data(), out.data());
            result.write(reinterpret_cast<const char*>(out.data()), outputs * sizeof(double));
        }
        result.close();
        if (!result) throw std::runtime_error("Could not write kernel results");
    }
    std::array<std::array<double, 9>, kernels.size()> times;
    Output out;
    for (size_t round = 0; round < 10; ++round) {
        for (size_t j = 0; j < kernels.size(); ++j) {
            const size_t k = (j+round)%kernels.size();
            Kernel volatile call = kernels[k];  // Retain the same scalar call boundary.
            auto start = std::chrono::steady_clock::now();
            for (size_t rep = 0; rep < 512; ++rep) {
                for (size_t i = 0; i < timing_points; ++i) call(inputs[i].data(), out.data());
            }
            auto duration = std::chrono::steady_clock::now() - start;
            if (round) {
                times[k][round-1] = std::chrono::duration<double, std::nano>(duration).count() /
                                    (512 * timing_points);
            }
        }
    }
    for (size_t k = 0; k < kernels.size(); ++k) {
        std::sort(times[k].begin(), times[k].end());
        std::cout << names[k] << " " << times[k][4]
                  << " " << times[k].front() << " " << times[k].back() << '\n';
    }
}
